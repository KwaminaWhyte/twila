//! The wgpu renderer: a scene becomes quads, batched by texture, drawn in
//! one render pass with one pipeline.
//!
//! Every quad has a mode: an image (sprites, backgrounds), a glyph from
//! the text atlas, or a circle (shapes, particles without an image)
//! drawn by its distance from the centre. Consecutive quads with the same
//! texture are one draw call, so a field of rocks is one call.

use std::cell::RefCell;
use std::collections::HashMap;
use std::rc::Rc;

pub use wgpu;

use crate::particles;
use crate::text::{self, Atlas};
use crate::{Assets, Item, Rgba, Scene};

#[repr(C)]
#[derive(Clone, Copy, Debug, bytemuck::Pod, bytemuck::Zeroable)]
struct Vertex {
    pos: [f32; 2],
    uv: [f32; 2],
    /// Premultiplied.
    color: [f32; 4],
    mode: f32,
}

const IMAGE: f32 = 0.0;
const CIRCLE: f32 = 1.0;
const GLYPH: f32 = 2.0;

const SHADER: &str = r#"
struct U { size: vec2<f32> };
@group(0) @binding(0) var<uniform> u: U;
@group(1) @binding(0) var tex: texture_2d<f32>;
@group(1) @binding(1) var samp: sampler;

struct V {
    @builtin(position) pos: vec4<f32>,
    @location(0) uv: vec2<f32>,
    @location(1) color: vec4<f32>,
    @location(2) mode: f32,
};

@vertex
fn vs(@location(0) pos: vec2<f32>, @location(1) uv: vec2<f32>, @location(2) color: vec4<f32>, @location(3) mode: f32) -> V {
    var o: V;
    let p = pos / u.size * 2.0 - 1.0;
    o.pos = vec4<f32>(p.x, -p.y, 0.0, 1.0);
    o.uv = uv;
    o.color = color;
    o.mode = mode;
    return o;
}

@fragment
fn fs(v: V) -> @location(0) vec4<f32> {
    let t = textureSample(tex, samp, v.uv);
    let d = length(v.uv * 2.0 - 1.0);
    let edge = max(fwidth(d), 0.0001);
    let circle = clamp((1.0 - d) / edge, 0.0, 1.0);
    if v.mode > 1.5 {
        return v.color * t.r;
    }
    if v.mode > 0.5 {
        return v.color * circle;
    }
    return t * v.color;
}
"#;

/// What a batch samples.
#[derive(Clone, PartialEq, Eq, Hash, Debug)]
enum Tex {
    White,
    Glyphs,
    Image(String),
}

struct Texture {
    bind: wgpu::BindGroup,
    _texture: wgpu::Texture,
}

/// What every canvas on a device draws with, made once per device: the
/// pipeline (compiling its shader was a quarter of a canvas's start on an
/// Adreno phone), its layouts and the sampler.
#[derive(Clone)]
struct Kit {
    format: wgpu::TextureFormat,
    pipeline: wgpu::RenderPipeline,
    uniform_layout: wgpu::BindGroupLayout,
    tex_layout: wgpu::BindGroupLayout,
    sampler: wgpu::Sampler,
}

/// Images on the GPU by name, shared by the canvases on one device: a menu
/// with a game in it and the game pushed over it hold `space.png` once, and
/// a new round doesn't decode it again. None: the image wasn't found.
type Images = Rc<RefCell<HashMap<String, Option<Rc<Texture>>>>>;

enum Target {
    Surface(wgpu::Surface<'static>, wgpu::SurfaceConfiguration),
    Offscreen(wgpu::Texture),
}

/// Draws scenes onto one surface (a game's canvas view) or offscreen.
/// Frames the CPU may get ahead of the GPU.
const IN_FLIGHT: usize = 2;

pub struct Renderer {
    device: wgpu::Device,
    queue: wgpu::Queue,
    target: Target,
    kit: Kit,
    images: Images,
    uniforms: wgpu::Buffer,
    uniform_bind: wgpu::BindGroup,
    textures: HashMap<Tex, Option<Rc<Texture>>>,
    atlas: Atlas,
    atlas_texture: Option<wgpu::Texture>,
    vertex_buf: wgpu::Buffer,
    vertex_cap: usize,
    /// Reused staging memory for each frame's vertices. `queue.write_buffer`
    /// makes a new staging buffer every call, and Metal keeps the freed
    /// pages: tens of MB after a few frames on an iPhone.
    belt: wgpu::util::StagingBelt,
    /// The size the uniforms hold, so they're written only when it changes.
    uniform_size: [f32; 4],
    /// Frames sent to the GPU and not known to be done, oldest first. At
    /// most `IN_FLIGHT`: the CPU never runs further ahead, so staging and
    /// command memory stays bounded even without a display to pace it.
    in_flight: std::collections::VecDeque<wgpu::SubmissionIndex>,
    assets: Rc<dyn Assets>,
    particles: particles::System,
    /// Size in pixels, and pixels per view point.
    pub width: u32,
    pub height: u32,
    pub scale: f32,
    /// Draw calls in the last frame.
    pub draws: usize,
    /// Images that weren't found, said once each.
    pub missing: Vec<String>,
}

/// Why a renderer couldn't start.
#[derive(Debug)]
pub struct Error(pub String);

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

/// The wgpu instance: Metal on Apple platforms, Vulkan then GLES elsewhere.
pub fn instance() -> wgpu::Instance {
    instance_with(wgpu::Backends::METAL | wgpu::Backends::VULKAN | wgpu::Backends::GL)
}

fn instance_with(backends: wgpu::Backends) -> wgpu::Instance {
    let mut desc = wgpu::InstanceDescriptor::new_without_display_handle();
    desc.backends = backends;
    // No indirect draws, so no indirect-call validation: it sets up compute
    // pipelines and buffers of its own. Debug builds keep wgpu's checks.
    if !cfg!(debug_assertions) {
        desc.flags = wgpu::InstanceFlags::empty();
    }
    wgpu::Instance::new(desc)
}

/// The app's GPU: the wgpu instance, and one device every canvas shares.
/// Each device costs the driver memory of its own (about 15 MB on an Adreno
/// phone), so a menu with a game in it and the game pushed over it don't
/// pay twice.
pub struct Gpu {
    pub instance: wgpu::Instance,
    backends: wgpu::Backends,
    device: Option<Shared>,
}

/// The device and what canvases on it share.
struct Shared {
    adapter: wgpu::Adapter,
    device: wgpu::Device,
    queue: wgpu::Queue,
    kit: Option<Kit>,
    images: Images,
}

impl Gpu {
    /// Metal or Vulkan. GLES only if those can't draw ([`Gpu::fall_back`]):
    /// a GLES instance makes an EGL context as it starts, and on a phone
    /// with Vulkan that is a second driver loaded for nothing.
    pub fn new() -> Gpu {
        let backends = wgpu::Backends::METAL | wgpu::Backends::VULKAN;
        Gpu {
            instance: instance_with(backends),
            backends,
            device: None,
        }
    }

    /// Start over on GLES, after Metal or Vulkan couldn't draw to a
    /// surface; false if this is GLES already. Surfaces made from the old
    /// instance must be made again.
    pub fn fall_back(&mut self) -> bool {
        if self.backends == wgpu::Backends::GL {
            return false;
        }
        self.backends = wgpu::Backends::GL;
        self.instance = instance_with(self.backends);
        self.device = None;
        true
    }

    /// The shared device, made on first use; a new one if the one there
    /// can't draw to `surface` (another GPU).
    fn shared_for(&mut self, surface: &wgpu::Surface<'static>) -> Result<&mut Shared, Error> {
        let usable = self
            .device
            .as_ref()
            .is_some_and(|s| s.adapter.is_surface_supported(surface));
        if !usable {
            let (adapter, device, queue) = Renderer::device(&self.instance, Some(surface))?;
            self.device = Some(Shared {
                adapter,
                device,
                queue,
                kit: None,
                images: Default::default(),
            });
        }
        Ok(self.device.as_mut().expect("made above"))
    }

    /// Whether a device is held.
    pub fn has_device(&self) -> bool {
        self.device.is_some()
    }

    /// Let the device go once no canvas uses it (renderers hold their own
    /// handles, so it lives on until the last of them is dropped).
    pub fn release_device(&mut self) {
        self.device = None;
    }
}

impl Default for Gpu {
    fn default() -> Self {
        Gpu::new()
    }
}

impl Kit {
    fn new(device: &wgpu::Device, format: wgpu::TextureFormat) -> Kit {
        let shader = device.create_shader_module(wgpu::ShaderModuleDescriptor {
            label: Some("twila canvas"),
            source: wgpu::ShaderSource::Wgsl(SHADER.into()),
        });
        let uniform_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[wgpu::BindGroupLayoutEntry {
                binding: 0,
                visibility: wgpu::ShaderStages::VERTEX,
                ty: wgpu::BindingType::Buffer {
                    ty: wgpu::BufferBindingType::Uniform,
                    has_dynamic_offset: false,
                    min_binding_size: None,
                },
                count: None,
            }],
        });
        let tex_layout = device.create_bind_group_layout(&wgpu::BindGroupLayoutDescriptor {
            label: None,
            entries: &[
                wgpu::BindGroupLayoutEntry {
                    binding: 0,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Texture {
                        sample_type: wgpu::TextureSampleType::Float { filterable: true },
                        view_dimension: wgpu::TextureViewDimension::D2,
                        multisampled: false,
                    },
                    count: None,
                },
                wgpu::BindGroupLayoutEntry {
                    binding: 1,
                    visibility: wgpu::ShaderStages::FRAGMENT,
                    ty: wgpu::BindingType::Sampler(wgpu::SamplerBindingType::Filtering),
                    count: None,
                },
            ],
        });
        let layout = device.create_pipeline_layout(&wgpu::PipelineLayoutDescriptor {
            label: None,
            bind_group_layouts: &[Some(&uniform_layout), Some(&tex_layout)],
            immediate_size: 0,
        });
        let attrs =
            wgpu::vertex_attr_array![0 => Float32x2, 1 => Float32x2, 2 => Float32x4, 3 => Float32];
        let pipeline = device.create_render_pipeline(&wgpu::RenderPipelineDescriptor {
            label: Some("twila canvas"),
            layout: Some(&layout),
            vertex: wgpu::VertexState {
                module: &shader,
                entry_point: Some("vs"),
                compilation_options: Default::default(),
                buffers: &[Some(wgpu::VertexBufferLayout {
                    array_stride: std::mem::size_of::<Vertex>() as u64,
                    step_mode: wgpu::VertexStepMode::Vertex,
                    attributes: &attrs,
                })],
            },
            fragment: Some(wgpu::FragmentState {
                module: &shader,
                entry_point: Some("fs"),
                compilation_options: Default::default(),
                targets: &[Some(wgpu::ColorTargetState {
                    format,
                    blend: Some(wgpu::BlendState::PREMULTIPLIED_ALPHA_BLENDING),
                    write_mask: wgpu::ColorWrites::ALL,
                })],
            }),
            primitive: wgpu::PrimitiveState::default(),
            depth_stencil: None,
            multisample: wgpu::MultisampleState::default(),
            multiview_mask: None,
            cache: None,
        });
        let sampler = device.create_sampler(&wgpu::SamplerDescriptor {
            mag_filter: wgpu::FilterMode::Linear,
            min_filter: wgpu::FilterMode::Linear,
            ..Default::default()
        });
        Kit {
            format,
            pipeline,
            uniform_layout,
            tex_layout,
            sampler,
        }
    }
}

impl Renderer {
    /// A renderer for a surface the host made (its canvas view's layer),
    /// on the app's shared device.
    pub fn for_surface(
        gpu: &mut Gpu,
        surface: wgpu::Surface<'static>,
        width: u32,
        height: u32,
        scale: f32,
        assets: Rc<dyn Assets>,
    ) -> Result<Renderer, Error> {
        let shared = gpu.shared_for(&surface)?;
        let (adapter, device, queue) = (&shared.adapter, &shared.device, &shared.queue);
        let caps = surface.get_capabilities(adapter);
        let format = caps
            .formats
            .iter()
            .copied()
            .find(|f| !f.is_srgb())
            .or_else(|| caps.formats.first().copied())
            .ok_or_else(|| Error("the surface has no formats".into()))?;
        let mut config = surface
            .get_default_config(adapter, width.max(1), height.max(1))
            .ok_or_else(|| Error("the surface isn't supported by the GPU".into()))?;
        config.format = format;
        config.present_mode = wgpu::PresentMode::Fifo;
        config.desired_maximum_frame_latency = 2;
        config.alpha_mode = caps
            .alpha_modes
            .first()
            .copied()
            .unwrap_or(wgpu::CompositeAlphaMode::Auto);
        surface.configure(device, &config);
        let kit = match &shared.kit {
            Some(k) if k.format == format => k.clone(),
            _ => {
                let k = Kit::new(device, format);
                shared.kit = Some(k.clone());
                k
            }
        };
        Ok(Self::with(
            device.clone(),
            queue.clone(),
            Target::Surface(surface, config),
            kit,
            shared.images.clone(),
            width,
            height,
            scale,
            assets,
        ))
    }

    /// A renderer that draws into a texture, for tests and screenshots.
    pub fn offscreen(width: u32, height: u32, assets: Rc<dyn Assets>) -> Result<Renderer, Error> {
        let instance = instance();
        let (_, device, queue) = Self::device(&instance, None)?;
        let format = wgpu::TextureFormat::Rgba8Unorm;
        let texture = device.create_texture(&wgpu::TextureDescriptor {
            label: Some("twila offscreen"),
            size: wgpu::Extent3d {
                width,
                height,
                depth_or_array_layers: 1,
            },
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::RENDER_ATTACHMENT | wgpu::TextureUsages::COPY_SRC,
            view_formats: &[],
        });
        let kit = Kit::new(&device, format);
        Ok(Self::with(
            device,
            queue,
            Target::Offscreen(texture),
            kit,
            Default::default(),
            width,
            height,
            1.0,
            assets,
        ))
    }

    fn device(
        instance: &wgpu::Instance,
        surface: Option<&wgpu::Surface<'static>>,
    ) -> Result<(wgpu::Adapter, wgpu::Device, wgpu::Queue), Error> {
        let adapter = pollster::block_on(instance.request_adapter(&wgpu::RequestAdapterOptions {
            power_preference: wgpu::PowerPreference::LowPower,
            force_fallback_adapter: false,
            compatible_surface: surface,
            apply_limit_buckets: false,
        }))
        .map_err(|e| Error(format!("no GPU for the canvas: {e}")))?;
        let (device, queue) = pollster::block_on(adapter.request_device(&wgpu::DeviceDescriptor {
            label: Some("twila canvas"),
            // GLES 3.0 phones too.
            required_limits:
                wgpu::Limits::downlevel_webgl2_defaults().using_resolution(adapter.limits()),
            // Blocks of 4 MB, not `MemoryUsage`'s 8: a 2D game's textures
            // fit in one, and what a block leaves empty is memory the app
            // holds for nothing (12 MB reserved for 5 used on an Adreno
            // phone with 8 MB blocks).
            memory_hints: wgpu::MemoryHints::Manual {
                suballocated_device_memory_block_size: 4 << 20..64 << 20,
            },
            ..Default::default()
        }))
        .map_err(|e| Error(format!("the GPU didn't start: {e}")))?;
        Ok((adapter, device, queue))
    }

    #[allow(clippy::too_many_arguments)]
    fn with(
        device: wgpu::Device,
        queue: wgpu::Queue,
        target: Target,
        kit: Kit,
        images: Images,
        width: u32,
        height: u32,
        scale: f32,
        assets: Rc<dyn Assets>,
    ) -> Renderer {
        let uniforms = device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: 16,
            usage: wgpu::BufferUsages::UNIFORM | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        });
        let uniform_bind = device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &kit.uniform_layout,
            entries: &[wgpu::BindGroupEntry {
                binding: 0,
                resource: uniforms.as_entire_binding(),
            }],
        });
        let vertex_cap = 6 * 512;
        let vertex_buf = Self::vertex_buffer(&device, vertex_cap);
        let belt = wgpu::util::StagingBelt::new(device.clone(), 256 * 1024);
        let mut r = Renderer {
            belt,
            uniform_size: [0.0; 4],
            in_flight: Default::default(),
            device,
            queue,
            target,
            kit,
            images,
            uniforms,
            uniform_bind,
            textures: HashMap::new(),
            atlas: Atlas::new(),
            atlas_texture: None,
            vertex_buf,
            vertex_cap,
            assets,
            particles: particles::System::default(),
            width,
            height,
            scale,
            draws: 0,
            missing: Vec::new(),
        };
        let white = r.texture_from(1, 1, &[255, 255, 255, 255], wgpu::TextureFormat::Rgba8Unorm);
        r.textures.insert(Tex::White, Some(Rc::new(white)));
        r
    }

    fn vertex_buffer(device: &wgpu::Device, vertices: usize) -> wgpu::Buffer {
        device.create_buffer(&wgpu::BufferDescriptor {
            label: Some("twila quads"),
            size: (vertices * std::mem::size_of::<Vertex>()) as u64,
            usage: wgpu::BufferUsages::VERTEX | wgpu::BufferUsages::COPY_DST,
            mapped_at_creation: false,
        })
    }

    /// The view changed size (pixels) or density.
    pub fn resize(&mut self, width: u32, height: u32, scale: f32) {
        self.width = width.max(1);
        self.height = height.max(1);
        self.scale = scale;
        if let Target::Surface(surface, config) = &mut self.target {
            config.width = self.width;
            config.height = self.height;
            surface.configure(&self.device, config);
        }
    }

    /// Draw `scene`; `dt` moves particles on.
    pub fn render(&mut self, scene: &Scene, dt: f32) {
        self.particles.step(scene, dt);
        let t = scene.fit.transform(
            (scene.width, scene.height),
            (self.width as f32, self.height as f32),
        );
        let (sx, sy) = t.scale;
        let (ox, oy) = t.offset;
        let map = |x: f32, y: f32| (ox + x * sx, oy + y * sy);

        let mut verts: Vec<Vertex> = Vec::with_capacity(scene.items.len() * 6);
        let mut batches: Vec<(Tex, u32, u32)> = Vec::new();
        let push = |verts: &mut Vec<Vertex>,
                    batches: &mut Vec<(Tex, u32, u32)>,
                    tex: Tex,
                    quad: [Vertex; 6]| {
            let start = verts.len() as u32;
            verts.extend_from_slice(&quad);
            match batches.last_mut() {
                Some((t, _, n)) if *t == tex => *n += 6,
                _ => batches.push((tex, start, 6)),
            }
        };

        let particles: Vec<Item> = self.particles.items().collect();
        for item in scene.items.iter().chain(particles.iter()) {
            match item {
                Item::Background { image } => {
                    let tex = self.image(image);
                    let (x0, y0) = map(0.0, 0.0);
                    let (x1, y1) = map(scene.width, scene.height);
                    let color = if tex == Tex::White {
                        [0.2, 0.2, 0.25, 1.0]
                    } else {
                        [1.0; 4]
                    };
                    push(
                        &mut verts,
                        &mut batches,
                        tex,
                        quad(x0, y0, x1, y1, [0.0, 0.0, 1.0, 1.0], color, IMAGE, 0.0),
                    );
                }
                Item::Sprite {
                    image,
                    x,
                    y,
                    w,
                    h,
                    rotation,
                    alpha,
                    ..
                } => {
                    let tex = self.image(image);
                    let (cx, cy) = map(*x, *y);
                    let (hw, hh) = (w * sx / 2.0, h * sy / 2.0);
                    let a = alpha.clamp(0.0, 1.0);
                    let color = if tex == Tex::White {
                        [0.55 * a, 0.55 * a, 0.6 * a, a]
                    } else {
                        [a; 4]
                    };
                    push(
                        &mut verts,
                        &mut batches,
                        tex,
                        quad(
                            cx - hw,
                            cy - hh,
                            cx + hw,
                            cy + hh,
                            [0.0, 0.0, 1.0, 1.0],
                            color,
                            IMAGE,
                            *rotation,
                        ),
                    );
                }
                Item::Rect {
                    x, y, w, h, color, ..
                } => {
                    let (cx, cy) = map(*x, *y);
                    let (hw, hh) = (w * sx / 2.0, h * sy / 2.0);
                    push(
                        &mut verts,
                        &mut batches,
                        Tex::White,
                        quad(
                            cx - hw,
                            cy - hh,
                            cx + hw,
                            cy + hh,
                            [0.0, 0.0, 1.0, 1.0],
                            premul(*color),
                            IMAGE,
                            0.0,
                        ),
                    );
                }
                Item::Circle { x, y, r, color, .. } => {
                    let (cx, cy) = map(*x, *y);
                    let (rx, ry) = (r * sx, r * sy);
                    push(
                        &mut verts,
                        &mut batches,
                        Tex::White,
                        quad(
                            cx - rx,
                            cy - ry,
                            cx + rx,
                            cy + ry,
                            [0.0, 0.0, 1.0, 1.0],
                            premul(*color),
                            CIRCLE,
                            0.0,
                        ),
                    );
                }
                Item::Text {
                    text,
                    x,
                    y,
                    size,
                    color,
                } => {
                    let (px, py) = map(*x, *y);
                    let placed = self.atlas.layout(text, size * sy, px, py);
                    let (aw, ah) = (text::SIZE as f32, self.atlas.height as f32);
                    for p in placed {
                        let g = p.glyph;
                        let uv = [
                            g.x as f32 / aw,
                            g.y as f32 / ah,
                            (g.x + g.w) as f32 / aw,
                            (g.y + g.h) as f32 / ah,
                        ];
                        push(
                            &mut verts,
                            &mut batches,
                            Tex::Glyphs,
                            quad(
                                p.x,
                                p.y,
                                p.x + g.w as f32,
                                p.y + g.h as f32,
                                uv,
                                premul(*color),
                                GLYPH,
                                0.0,
                            ),
                        );
                    }
                }
                // Drawn by the particle system.
                Item::Particles { .. } => {}
            }
        }
        self.upload_atlas();

        if verts.len() > self.vertex_cap {
            self.vertex_cap = verts.len().next_power_of_two();
            self.vertex_buf = Self::vertex_buffer(&self.device, self.vertex_cap);
        }
        let size = [self.width as f32, self.height as f32, 0.0, 0.0];
        if size != self.uniform_size {
            self.uniform_size = size;
            self.queue
                .write_buffer(&self.uniforms, 0, bytemuck::cast_slice(&size));
        }

        let frame = match &self.target {
            Target::Surface(surface, _) => match surface.get_current_texture() {
                wgpu::CurrentSurfaceTexture::Success(f)
                | wgpu::CurrentSurfaceTexture::Suboptimal(f) => Some(f),
                _ => return,
            },
            Target::Offscreen(_) => None,
        };
        let view = match (&frame, &self.target) {
            (Some(f), _) => f.texture.create_view(&Default::default()),
            (None, Target::Offscreen(t)) => t.create_view(&Default::default()),
            _ => return,
        };
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        let bytes: &[u8] = bytemuck::cast_slice(&verts);
        if let Some(n) = wgpu::BufferSize::new(bytes.len() as u64) {
            self.belt
                .write_buffer(&mut encoder, &self.vertex_buf, 0, n)
                .copy_from_slice(bytes);
        }
        {
            let [r, g, b, a] = scene.clear.0;
            let mut pass = encoder.begin_render_pass(&wgpu::RenderPassDescriptor {
                label: Some("twila canvas"),
                color_attachments: &[Some(wgpu::RenderPassColorAttachment {
                    view: &view,
                    depth_slice: None,
                    resolve_target: None,
                    ops: wgpu::Operations {
                        load: wgpu::LoadOp::Clear(wgpu::Color {
                            r: r as f64,
                            g: g as f64,
                            b: b as f64,
                            a: a as f64,
                        }),
                        store: wgpu::StoreOp::Store,
                    },
                })],
                ..Default::default()
            });
            // Only the game's area: what's off it doesn't show in the bars.
            let (x0, y0) = map(0.0, 0.0);
            let (x1, y1) = map(scene.width, scene.height);
            let clip = |v: f32, max: u32| v.round().clamp(0.0, max as f32) as u32;
            let (cx0, cy0) = (clip(x0, self.width), clip(y0, self.height));
            let (cx1, cy1) = (clip(x1, self.width), clip(y1, self.height));
            if cx1 > cx0 && cy1 > cy0 {
                pass.set_scissor_rect(cx0, cy0, cx1 - cx0, cy1 - cy0);
            }
            pass.set_pipeline(&self.kit.pipeline);
            pass.set_bind_group(0, &self.uniform_bind, &[]);
            pass.set_vertex_buffer(0, self.vertex_buf.slice(..));
            self.draws = 0;
            for (tex, start, count) in &batches {
                let Some(Some(t)) = self.textures.get(tex) else {
                    continue;
                };
                pass.set_bind_group(1, &t.bind, &[]);
                pass.draw(*start..*start + *count, 0..1);
                self.draws += 1;
            }
        }
        self.belt.finish();
        self.in_flight
            .push_back(self.queue.submit([encoder.finish()]));
        self.belt.recall();
        // Wait for the frame before last if it's still drawing; otherwise
        // just collect what the GPU has finished (the belt's chunks too).
        let wait = if self.in_flight.len() > IN_FLIGHT {
            self.in_flight.pop_front().map(|i| wgpu::PollType::Wait {
                submission_index: Some(i),
                timeout: None,
            })
        } else {
            None
        };
        let _ = self.device.poll(wait.unwrap_or(wgpu::PollType::Poll));
        if let Some(f) = frame {
            self.queue.present(f);
        }
    }

    /// The image's texture (loaded on first use), or white for a box.
    fn image(&mut self, name: &str) -> Tex {
        let key = Tex::Image(name.to_string());
        if !self.textures.contains_key(&key) {
            let shared = self.images.borrow().get(name).cloned();
            let t = shared.unwrap_or_else(|| {
                let t = self
                    .assets
                    .load(name)
                    .and_then(|bytes| decode_png(&bytes))
                    .map(|(w, h, px)| {
                        Rc::new(self.texture_from(w, h, &px, wgpu::TextureFormat::Rgba8Unorm))
                    });
                self.images.borrow_mut().insert(name.to_string(), t.clone());
                t
            });
            if t.is_none() {
                self.missing.push(name.to_string());
            }
            self.textures.insert(key.clone(), t);
        }
        match self.textures.get(&key) {
            Some(Some(_)) => key,
            _ => Tex::White,
        }
    }

    fn upload_atlas(&mut self) {
        let Some((y0, y1)) = self.atlas.dirty.take() else {
            return;
        };
        // New, or the atlas grew: a texture its size, uploaded whole.
        if self
            .atlas_texture
            .as_ref()
            .is_none_or(|t| t.height() != self.atlas.height)
        {
            let t = self.texture_from(
                text::SIZE,
                self.atlas.height,
                &self.atlas.pixels,
                wgpu::TextureFormat::R8Unorm,
            );
            self.atlas_texture = Some(t._texture.clone());
            self.textures.insert(Tex::Glyphs, Some(Rc::new(t)));
            return;
        }
        let Some(t) = &self.atlas_texture else { return };
        let rows = &self.atlas.pixels[(y0 * text::SIZE) as usize..(y1 * text::SIZE) as usize];
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: t,
                mip_level: 0,
                origin: wgpu::Origin3d { x: 0, y: y0, z: 0 },
                aspect: wgpu::TextureAspect::All,
            },
            rows,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(text::SIZE),
                rows_per_image: None,
            },
            wgpu::Extent3d {
                width: text::SIZE,
                height: y1 - y0,
                depth_or_array_layers: 1,
            },
        );
    }

    fn texture_from(&self, w: u32, h: u32, px: &[u8], format: wgpu::TextureFormat) -> Texture {
        let size = wgpu::Extent3d {
            width: w,
            height: h,
            depth_or_array_layers: 1,
        };
        let texture = self.device.create_texture(&wgpu::TextureDescriptor {
            label: None,
            size,
            mip_level_count: 1,
            sample_count: 1,
            dimension: wgpu::TextureDimension::D2,
            format,
            usage: wgpu::TextureUsages::TEXTURE_BINDING | wgpu::TextureUsages::COPY_DST,
            view_formats: &[],
        });
        let bpp = if format == wgpu::TextureFormat::R8Unorm {
            1
        } else {
            4
        };
        self.queue.write_texture(
            wgpu::TexelCopyTextureInfo {
                texture: &texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            px,
            wgpu::TexelCopyBufferLayout {
                offset: 0,
                bytes_per_row: Some(w * bpp),
                rows_per_image: None,
            },
            size,
        );
        let view = texture.create_view(&Default::default());
        let bind = self.device.create_bind_group(&wgpu::BindGroupDescriptor {
            label: None,
            layout: &self.kit.tex_layout,
            entries: &[
                wgpu::BindGroupEntry {
                    binding: 0,
                    resource: wgpu::BindingResource::TextureView(&view),
                },
                wgpu::BindGroupEntry {
                    binding: 1,
                    resource: wgpu::BindingResource::Sampler(&self.kit.sampler),
                },
            ],
        });
        Texture {
            bind,
            _texture: texture,
        }
    }

    /// The offscreen picture as RGBA rows (tests).
    pub fn read_pixels(&self) -> Option<Vec<u8>> {
        let Target::Offscreen(texture) = &self.target else {
            return None;
        };
        let row = (self.width * 4).div_ceil(256) * 256;
        let buf = self.device.create_buffer(&wgpu::BufferDescriptor {
            label: None,
            size: (row * self.height) as u64,
            usage: wgpu::BufferUsages::COPY_DST | wgpu::BufferUsages::MAP_READ,
            mapped_at_creation: false,
        });
        let mut encoder = self
            .device
            .create_command_encoder(&wgpu::CommandEncoderDescriptor { label: None });
        encoder.copy_texture_to_buffer(
            wgpu::TexelCopyTextureInfo {
                texture,
                mip_level: 0,
                origin: wgpu::Origin3d::ZERO,
                aspect: wgpu::TextureAspect::All,
            },
            wgpu::TexelCopyBufferInfo {
                buffer: &buf,
                layout: wgpu::TexelCopyBufferLayout {
                    offset: 0,
                    bytes_per_row: Some(row),
                    rows_per_image: None,
                },
            },
            wgpu::Extent3d {
                width: self.width,
                height: self.height,
                depth_or_array_layers: 1,
            },
        );
        self.queue.submit([encoder.finish()]);
        let slice = buf.slice(..);
        slice.map_async(wgpu::MapMode::Read, |_| {});
        self.device.poll(wgpu::PollType::wait_indefinitely()).ok()?;
        let data = slice.get_mapped_range().ok()?;
        let mut out = Vec::with_capacity((self.width * self.height * 4) as usize);
        for y in 0..self.height {
            let at = (y * row) as usize;
            out.extend_from_slice(&data[at..at + (self.width * 4) as usize]);
        }
        Some(out)
    }

    pub fn format(&self) -> wgpu::TextureFormat {
        self.kit.format
    }

    /// The device's GPU memory as wgpu's allocator sees it, for the host's
    /// reports: what's used of what's reserved, by block, or None where
    /// the backend keeps no report (GLES, Metal). The device is shared, so
    /// every canvas reports the same totals.
    pub fn memory(&self) -> Option<String> {
        let r = self.device.generate_allocator_report()?;
        let mb = |b: u64| b as f64 / (1024.0 * 1024.0);
        let mut big: Vec<_> = r
            .allocations
            .iter()
            .map(|a| (a.size, a.name.as_str()))
            .collect();
        big.sort_by_key(|a| std::cmp::Reverse(a.0));
        let top: Vec<String> = big
            .iter()
            .take(4)
            .map(|(s, n)| format!("{n} {:.2}", mb(*s)))
            .collect();
        Some(format!(
            "{:.1} of {:.1} MB in blocks of {:?} MB ({} allocations; largest: {})",
            mb(r.total_allocated_bytes),
            mb(r.total_reserved_bytes),
            r.blocks.iter().map(|b| mb(b.size)).collect::<Vec<_>>(),
            r.allocations.len(),
            top.join(", ")
        ))
    }
}

fn premul(c: Rgba) -> [f32; 4] {
    let [r, g, b, a] = c.0;
    [r * a, g * a, b * a, a]
}

/// Six vertices for the rectangle (x0, y0)-(x1, y1), turned by `rotation`
/// radians about its centre.
#[allow(clippy::too_many_arguments)]
fn quad(
    x0: f32,
    y0: f32,
    x1: f32,
    y1: f32,
    uv: [f32; 4],
    color: [f32; 4],
    mode: f32,
    rotation: f32,
) -> [Vertex; 6] {
    let (cx, cy) = ((x0 + x1) / 2.0, (y0 + y1) / 2.0);
    let (s, c) = rotation.sin_cos();
    let at = |x: f32, y: f32| {
        if rotation == 0.0 {
            [x, y]
        } else {
            let (dx, dy) = (x - cx, y - cy);
            [cx + dx * c - dy * s, cy + dx * s + dy * c]
        }
    };
    let v = |p: [f32; 2], u: f32, w: f32| Vertex {
        pos: p,
        uv: [u, w],
        color,
        mode,
    };
    let (tl, tr, bl, br) = (at(x0, y0), at(x1, y0), at(x0, y1), at(x1, y1));
    [
        v(tl, uv[0], uv[1]),
        v(tr, uv[2], uv[1]),
        v(bl, uv[0], uv[3]),
        v(bl, uv[0], uv[3]),
        v(tr, uv[2], uv[1]),
        v(br, uv[2], uv[3]),
    ]
}

/// A PNG as premultiplied RGBA.
pub fn decode_png(bytes: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let mut d = png::Decoder::new(std::io::Cursor::new(bytes));
    d.set_transformations(
        png::Transformations::normalize_to_color8() | png::Transformations::ALPHA,
    );
    let mut reader = d.read_info().ok()?;
    let mut buf = vec![0; reader.output_buffer_size()?];
    let info = reader.next_frame(&mut buf).ok()?;
    let (w, h) = (info.width, info.height);
    let px = &buf[..info.buffer_size()];
    let mut rgba = Vec::with_capacity((w * h * 4) as usize);
    match info.color_type {
        png::ColorType::Rgba => rgba.extend_from_slice(px),
        png::ColorType::Rgb => px
            .chunks(3)
            .for_each(|c| rgba.extend_from_slice(&[c[0], c[1], c[2], 255])),
        png::ColorType::GrayscaleAlpha => px
            .chunks(2)
            .for_each(|c| rgba.extend_from_slice(&[c[0], c[0], c[0], c[1]])),
        png::ColorType::Grayscale => px
            .iter()
            .for_each(|&g| rgba.extend_from_slice(&[g, g, g, 255])),
        png::ColorType::Indexed => return None,
    }
    for p in rgba.chunks_mut(4) {
        let a = p[3] as u16;
        for c in &mut p[..3] {
            *c = ((*c as u16 * a + 127) / 255) as u8;
        }
    }
    Some((w, h, rgba))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{Fit, Folder};

    fn examples() -> Rc<dyn Assets> {
        Rc::new(Folder(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../examples/assets"),
        ))
    }

    fn pixel(px: &[u8], w: u32, x: u32, y: u32) -> [u8; 4] {
        let i = ((y * w + x) * 4) as usize;
        [px[i], px[i + 1], px[i + 2], px[i + 3]]
    }

    #[test]
    fn draws_a_scene() {
        let Ok(mut r) = Renderer::offscreen(200, 400, examples()) else {
            eprintln!("no GPU here; skipping");
            return;
        };
        // A 100 x 100 game in a 200 x 400 view: scale 2, bars of 100 above
        // and below.
        let mut s = Scene::new(100.0, 100.0, Fit::Contain);
        s.clear = Rgba([0.0, 0.0, 1.0, 1.0]);
        s.items = vec![
            Item::Rect {
                id: 1,
                x: 50.0,
                y: 50.0,
                w: 100.0,
                h: 100.0,
                color: Rgba([0.0, 1.0, 0.0, 1.0]),
            },
            Item::Circle {
                id: 2,
                x: 25.0,
                y: 25.0,
                r: 10.0,
                color: Rgba([1.0, 0.0, 0.0, 1.0]),
            },
            Item::Sprite {
                id: 3,
                image: "rock.png".into(),
                x: 75.0,
                y: 75.0,
                w: 36.0,
                h: 36.0,
                rotation: 0.0,
                alpha: 1.0,
            },
            Item::Text {
                text: "88".into(),
                x: 60.0,
                y: 4.0,
                size: 20.0,
                color: Rgba::WHITE,
            },
            // Off the game's area: clipped, not drawn in the bar.
            Item::Rect {
                id: 4,
                x: 50.0,
                y: -20.0,
                w: 20.0,
                h: 20.0,
                color: Rgba::WHITE,
            },
        ];
        r.render(&s, 1.0 / 60.0);
        let px = r.read_pixels().unwrap();
        let w = 200;
        assert_eq!(pixel(&px, w, 100, 20), [0, 0, 255, 255], "bar");
        assert_eq!(pixel(&px, w, 100, 90), [0, 0, 255, 255], "clipped");
        assert_eq!(pixel(&px, w, 190, 110), [0, 255, 0, 255], "rect");
        assert_eq!(pixel(&px, w, 50, 150), [255, 0, 0, 255], "circle centre");
        assert_eq!(
            pixel(&px, w, 50 + 25, 150),
            [0, 255, 0, 255],
            "outside the circle"
        );
        let rock = pixel(&px, w, 150, 250);
        assert!(
            rock[0] > 100 && rock[0] == rock[0].max(rock[2]),
            "rock {rock:?}"
        );
        // The text drew white pixels at the top right.
        let lit = (100..140)
            .flat_map(|y| (120..200).map(move |x| (x, y)))
            .filter(|(x, y)| pixel(&px, w, *x, *y) == [255, 255, 255, 255])
            .count();
        assert!(lit > 20, "text pixels: {lit}");
        // One batch per texture run: rect+circle (white), rock, glyphs, rect.
        assert_eq!(r.draws, 4);
        assert!(r.missing.is_empty());
    }

    /// `TWILA_SHOT=out.png cargo test -p twila-canvas --features gpu shot`
    /// draws a Dodge-like frame to look at.
    #[test]
    fn shot() {
        let Ok(path) = std::env::var("TWILA_SHOT") else {
            return;
        };
        let mut r = Renderer::offscreen(393, 852, examples()).unwrap();
        let mut s = Scene::new(360.0, 640.0, Fit::Contain);
        let rock = |id, x, y| Item::Sprite {
            id,
            image: "rock.png".into(),
            x,
            y,
            w: 36.0,
            h: 36.0,
            rotation: 0.4 * id as f32,
            alpha: 1.0,
        };
        s.items = vec![
            Item::Background {
                image: "space.png".into(),
            },
            rock(1, 60.0, 100.0),
            rock(2, 200.0, 300.0),
            rock(3, 300.0, 450.0),
            Item::Sprite {
                id: 9,
                image: "ship.png".into(),
                x: 180.0,
                y: 560.0,
                w: 40.0,
                h: 48.0,
                rotation: 0.0,
                alpha: 1.0,
            },
            Item::Circle {
                id: 10,
                x: 300.0,
                y: 80.0,
                r: 12.0,
                color: Rgba([1.0, 0.6, 0.1, 0.8]),
            },
            Item::Text {
                text: "12s".into(),
                x: 16.0,
                y: 16.0,
                size: 28.0,
                color: Rgba::WHITE,
            },
            Item::Particles {
                id: 11,
                image: String::new(),
                x: 200.0,
                y: 300.0,
                bursts: 1,
                count: 30,
                color: Rgba([1.0, 0.8, 0.3, 1.0]),
            },
        ];
        r.render(&s, 0.0);
        for _ in 0..12 {
            r.render(&s, 1.0 / 60.0);
        }
        let px = r.read_pixels().unwrap();
        let f = std::fs::File::create(path).unwrap();
        let mut e = png::Encoder::new(f, r.width, r.height);
        e.set_color(png::ColorType::Rgba);
        e.set_depth(png::BitDepth::Eight);
        e.write_header().unwrap().write_image_data(&px).unwrap();
    }

    /// Memory stays flat over many frames (staging is reused, the CPU stays
    /// at most two frames ahead). Needs a GPU, so only when asked:
    /// `TWILA_LEAK=1 cargo test -p twila-canvas --features gpu --release leak -- --nocapture`
    #[test]
    fn leak() {
        if std::env::var("TWILA_LEAK").is_err() {
            return;
        }
        let mut r = Renderer::offscreen(804, 1748, examples()).unwrap();
        let mut s = Scene::new(360.0, 640.0, Fit::Contain);
        s.items.push(Item::Background {
            image: "space.png".into(),
        });
        for i in 0..20 {
            s.items.push(Item::Sprite {
                id: i,
                image: "rock.png".into(),
                x: 18.0 * i as f32,
                y: 300.0,
                w: 36.0,
                h: 36.0,
                rotation: 0.0,
                alpha: 1.0,
            });
        }
        s.items.push(Item::Text {
            text: "12s".into(),
            x: 16.0,
            y: 16.0,
            size: 28.0,
            color: Rgba::WHITE,
        });
        let rss = || {
            let out = std::process::Command::new("ps")
                .args(["-o", "rss=", "-p", &std::process::id().to_string()])
                .output()
                .unwrap();
            String::from_utf8_lossy(&out.stdout)
                .trim()
                .parse::<f64>()
                .unwrap()
                / 1024.0
        };
        let mut first = 0.0;
        for i in 0..3000 {
            r.render(&s, 1.0 / 120.0);
            if i == 500 {
                first = rss();
            }
        }
        let last = rss();
        eprintln!("after 500 frames {first:.1} MB, after 3000 {last:.1} MB");
        assert!(last - first < 4.0, "memory grows while drawing");
    }

    #[test]
    fn decodes_pngs_premultiplied() {
        let bytes = std::fs::read(
            std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR"))
                .join("../../examples/assets/ship.png"),
        )
        .unwrap();
        let (w, h, px) = decode_png(&bytes).unwrap();
        assert_eq!((w, h), (40, 48));
        assert!(
            px.chunks(4)
                .all(|p| p[0] <= p[3] && p[1] <= p[3] && p[2] <= p[3])
        );
    }
}
