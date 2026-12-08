//! Native code (ADR-017) through `dev.kente.KenteBridge`: an app's `extern
//! module` functions and the built-in modules, on the main thread.

use std::sync::OnceLock;

use jni::objects::{GlobalRef, JClass, JObject, JString, JValue};
use jni::{JNIEnv, JavaVM};
use kente_runtime::{Native, NativeAnswer};

/// The JVM and `KenteBridge`, found on the main thread.
static JAVA: OnceLock<(JavaVM, GlobalRef)> = OnceLock::new();

/// Native code for the runtime, or `None` if `KenteBridge` isn't there.
pub fn native(env: &mut JNIEnv) -> Option<Box<dyn Native>> {
    if JAVA.get().is_none() {
        let vm = env.get_java_vm().ok()?;
        // A failed lookup leaves a Java exception pending, which would fail
        // every JNI call after it (text measuring too): clear it.
        let class = match env.find_class("dev/kente/KenteBridge") {
            Ok(c) => c,
            Err(_) => {
                let _ = env.exception_clear();
                return None;
            }
        };
        let class = env.new_global_ref(class).ok()?;
        let _ = JAVA.set((vm, class));
    }
    Some(Box::new(Phone))
}

struct Phone;

impl Native for Phone {
    fn call(&mut self, id: u64, module: &str, name: &str, args: &str) -> NativeAnswer {
        let Some((vm, class)) = JAVA.get() else {
            return NativeAnswer::Missing;
        };
        let Ok(mut env) = vm.attach_current_thread() else {
            return NativeAnswer::Missing;
        };
        let r = (|| -> jni::errors::Result<Option<String>> {
            let m = env.new_string(module)?;
            let n = env.new_string(name)?;
            let a = env.new_string(args)?;
            let class: &JClass = class.as_obj().into();
            let out = env
                .call_static_method(
                    class,
                    "call",
                    "(JLjava/lang/String;Ljava/lang/String;Ljava/lang/String;)Ljava/lang/String;",
                    &[
                        JValue::Long(id as i64),
                        JValue::Object(&m),
                        JValue::Object(&n),
                        JValue::Object(&a),
                    ],
                )?
                .l()?;
            if out.is_null() {
                return Ok(None);
            }
            let s: String = env.get_string(&JString::from(out))?.into();
            let _ = env.delete_local_ref(JObject::from(m));
            Ok(Some(s))
        })();
        match r {
            // "=" and the reply, or "~" for one that comes later.
            Ok(Some(s)) => match s.split_at_checked(1) {
                Some(("=", json)) => NativeAnswer::Now(json.to_string()),
                Some(("~", _)) => NativeAnswer::Later,
                _ => NativeAnswer::Missing,
            },
            Ok(None) => NativeAnswer::Missing,
            Err(_) => {
                let _ = env.exception_describe();
                let _ = env.exception_clear();
                NativeAnswer::Missing
            }
        }
    }
}
