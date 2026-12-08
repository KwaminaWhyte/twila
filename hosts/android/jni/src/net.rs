//! Requests over `HttpURLConnection` (`dev.kente.KenteHttp`), on the
//! `kente-std` worker's threads: Android's own TLS, nothing added to the APK.

use std::sync::{Arc, OnceLock};

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::sys::{jboolean, jdouble, jlong};
use jni::{JNIEnv, JavaVM};
use kente_runtime::{HttpReply, HttpRequest};
use kente_std::http::Worker;

/// The JVM and `KenteHttp`, found on the main thread: a thread Rust starts
/// can't look up the app's classes itself.
static JAVA: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();

/// The network for the runtime, or `None` if `KenteHttp` isn't there.
pub fn worker(env: &mut JNIEnv) -> Option<Worker> {
    if JAVA.get().is_none() {
        let vm = env.get_java_vm().ok()?;
        let class = env.find_class("dev/kente/KenteHttp").ok()?;
        let class = env.new_global_ref(class).ok()?;
        let _ = JAVA.set((vm, class));
    }
    Some(Worker::new(Arc::new(fetch)))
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

/// `KenteNative.httpProgress(id, fraction)`: how far request `id` has got.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kente_KenteNative_httpProgress<'l>(
    _: JNIEnv<'l>,
    _: JClass<'l>,
    id: jlong,
    fraction: jdouble,
) {
    kente_std::http::progress(id as u64, fraction);
}

/// `KenteNative.httpCancelled(id)`: request `id`'s screen went away.
#[unsafe(no_mangle)]
pub extern "system" fn Java_dev_kente_KenteNative_httpCancelled<'l>(
    _: JNIEnv<'l>,
    _: JClass<'l>,
    id: jlong,
) -> jboolean {
    kente_std::http::cancelled(id as u64) as jboolean
}
