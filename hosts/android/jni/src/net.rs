//! Requests over `HttpURLConnection` (`dev.twila.TwilaHttp`), on the
//! `twila-std` worker's threads: Android's own TLS, nothing added to the APK.
//! Sockets and server-sent events go to `dev.twila.TwilaStreams` (OkHttp),
//! on the main thread.

use std::sync::{Arc, OnceLock};

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jdouble, jlong};
use jni::{JNIEnv, JavaVM};
use twila_runtime::{HttpReply, HttpRequest, StreamRequest};
use twila_std::http::{Streams, Worker};

/// The JVM and `TwilaHttp`, found on the main thread: a thread Rust starts
/// can't look up the app's classes itself.
static JAVA: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();
/// `TwilaStreams`, found the same way.
static STREAMS: OnceLock<GlobalRef> = OnceLock::new();

/// The network for the runtime, or `None` if `TwilaHttp` isn't there.
pub fn worker(env: &mut JNIEnv) -> Option<Worker> {
    if JAVA.get().is_none() {
        let vm = env.get_java_vm().ok()?;
        let class = match env.find_class("dev/twila/TwilaHttp") {
            Ok(c) => c,
            Err(_) => {
                // Pending, it would fail every JNI call after it.
                let _ = env.exception_clear();
                return None;
            }
        };
        let class = env.new_global_ref(class).ok()?;
        let _ = JAVA.set((vm, class));
    }
    if STREAMS.get().is_none() {
        match env.find_class("dev/twila/TwilaStreams") {
            Ok(c) => {
                if let Ok(g) = env.new_global_ref(c) {
                    let _ = STREAMS.set(g);
                }
            }
            Err(_) => {
                let _ = env.exception_clear();
            }
        }
    }
    let w = Worker::new(Arc::new(fetch));
    Some(match STREAMS.get() {
        Some(_) => w.with_streams(Box::new(Phone)),
        None => w,
    })
}

/// Sockets and event streams through `TwilaStreams`, on the main thread.
struct Phone;

impl Streams for Phone {
    fn open(&mut self, id: u64, req: &StreamRequest) -> bool {
        let headers: String = req
            .headers
            .iter()
            .map(|(k, v)| format!("{k}: {v}\n"))
            .collect();
        with_streams(|env, class| {
            let url = env.new_string(&req.url)?;
            let headers = env.new_string(&headers)?;
            env.call_static_method(
                class,
                "open",
                "(JZLjava/lang/String;Ljava/lang/String;)V",
                &[
                    JValue::Long(id as i64),
                    JValue::Bool(u8::from(req.socket)),
                    JValue::Object(&url),
                    JValue::Object(&headers),
                ],
            )?;
            Ok(())
        })
    }

    fn send(&mut self, id: u64, text: &str) {
        with_streams(|env, class| {
            let text = env.new_string(text)?;
            env.call_static_method(
                class,
                "send",
                "(JLjava/lang/String;)V",
                &[JValue::Long(id as i64), JValue::Object(&text)],
            )?;
            Ok(())
        });
    }

    fn close(&mut self, id: u64) {
        with_streams(|env, class| {
            env.call_static_method(class, "close", "(J)V", &[JValue::Long(id as i64)])?;
            Ok(())
        });
    }
}

/// Run `f` with the main thread's JNI env and `TwilaStreams`; false when
/// it couldn't (a Java exception, cleared).
fn with_streams(f: impl FnOnce(&mut JNIEnv, &JClass) -> jni::errors::Result<()>) -> bool {
    let (Some((vm, _)), Some(class)) = (JAVA.get(), STREAMS.get()) else {
        return false;
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return false;
    };
    let class: &JClass = class.as_obj().into();
    match env.with_local_frame(8, |env| f(env, class)) {
        Ok(()) => true,
        Err(_) => {
            let _ = env.exception_clear();
            false
        }
    }
}

fn fetch(wire: u64, req: &HttpRequest) -> HttpReply {
    let Some((vm, class)) = JAVA.get() else {
        return HttpReply::failed("the network isn't set up");
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return HttpReply::failed("the network isn't set up");
    };
    let headers: String = req
        .headers
        .iter()
        .map(|(k, v)| format!("{k}: {v}\n"))
        .collect();
    let r = (|| -> jni::errors::Result<String> {
        let method = env.new_string(&req.method)?;
        let url = env.new_string(&req.url)?;
        let headers = env.new_string(&headers)?;
        let body: JObject = match &req.body {
            Some(b) => env.byte_array_from_slice(b)?.into(),
            None => JObject::null(),
        };
        let to: JObject = match &req.to {
            Some(p) => env.new_string(p.to_string_lossy())?.into(),
            None => JObject::null(),
        };
        let class: &JClass = class.as_obj().into();
        let out = env
            .call_static_method(
                class,
                "fetch",
                "(JLjava/lang/String;Ljava/lang/String;Ljava/lang/String;[BLjava/lang/String;I)Ljava/lang/String;",
                &[
                    JValue::Long(wire as i64),
                    JValue::Object(&method),
                    JValue::Object(&url),
                    JValue::Object(&headers),
                    JValue::Object(&body),
                    JValue::Object(&to),
                    JValue::Int(req.timeout.as_millis().min(i32::MAX as u128) as i32),
                ],
            )?
            .l()?;
        Ok(env.get_string(&JString::from(out))?.into())
    })();
    match r {
        Ok(text) => HttpReply::parse(&text),
        Err(_) => {
            let _ = env.exception_clear();
            HttpReply::failed("the request couldn't be made")
        }
    }
}

/// `TwilaNative.httpProgress(id, fraction)`: how far request `id` has got.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_httpProgress<'l>(
    _: JNIEnv<'l>,
    _: JClass<'l>,
    id: jlong,
    fraction: jdouble,
) {
    twila_std::http::progress(id as u64, fraction);
}

/// `TwilaNative.httpCancelled(id)`: request `id`'s screen went away.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_twila_TwilaNative_httpCancelled<'l>(
    _: JNIEnv<'l>,
    _: JClass<'l>,
    id: jlong,
) -> jboolean {
    twila_std::http::cancelled(id as u64) as jboolean
}
