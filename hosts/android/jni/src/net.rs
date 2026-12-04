//! Requests over `HttpURLConnection` (`dev.kente.KenteHttp`), on the
//! `kente-std` worker's threads: Android's own TLS, nothing added to the APK.

use std::sync::{Arc, OnceLock};
use std::time::Duration;

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use kente_runtime::{HttpReply, HttpRequest};
use kente_std::http::{Policy, Worker};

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
    Some(Worker::new(Arc::new(fetch), Policy::default()))
}

fn fetch(req: &HttpRequest, timeout: Duration) -> HttpReply {
    let Some((vm, class)) = JAVA.get() else {
        return HttpReply::failed("the network isn't set up");
    };
    let Ok(mut env) = vm.attach_current_thread() else {
        return HttpReply::failed("the network isn't set up");
    };
    let r = (|| -> jni::errors::Result<String> {
        let method = env.new_string(&req.method)?;
        let url = env.new_string(&req.url)?;
        let body: JObject = match &req.body {
            Some(b) => env.new_string(b)?.into(),
            None => JObject::null(),
        };
        let class: &JClass = class.as_obj().into();
        let out = env
            .call_static_method(
                class,
                "fetch",
                "(Ljava/lang/String;Ljava/lang/String;Ljava/lang/String;I)Ljava/lang/String;",
                &[
                    JValue::Object(&method),
                    JValue::Object(&url),
                    JValue::Object(&body),
                    JValue::Int(timeout.as_millis().min(i32::MAX as u128) as i32),
                ],
            )?
            .l()?;
        Ok(env.get_string(&JString::from(out))?.into())
    })();
    match r {
        // "status\nbody"
        Ok(text) => {
            let (status, body) = text.split_once('\n').unwrap_or((&text, ""));
            HttpReply {
                status: status.parse().unwrap_or(0),
                body: body.to_string(),
            }
        }
        Err(_) => {
            let _ = env.exception_clear();
            HttpReply::failed("the request couldn't be made")
        }
    }
}
