//! The way to the activity and back. Both directions carry one JSON string, so there is one Java
//! method to call and one native method to export, whatever is said.

use std::sync::Arc;

use jni::objects::{Global, JObject, JString};
use jni::{EnvUnowned, JavaVM, jni_sig, jni_str};
use serde_json::{Value, json};

/// `MainActivity`, from any thread.
struct Activity {
    vm: JavaVM,
    object: Global<JObject<'static>>,
}

impl psg_android::Host for Activity {
    fn request(&self, op: &str, args: &Value) -> Result<Value, String> {
        let message = json!({ "op": op, "args": args }).to_string();
        let answer = self
            .vm
            .attach_current_thread(|env| -> jni::errors::Result<String> {
                let message = env.new_string(message)?;
                let answer =
                    env.call_method(&self.object, jni_str!("request"), jni_sig!("(Ljava/lang/String;)Ljava/lang/String;"), &[(&message).into()])?;
                let answer = answer.l()?;
                env.cast_local::<JString>(answer)?.try_to_string(env)
            })
            .map_err(|e| format!("Android didn't answer {op}: {e}"))?;
        let mut answer: Value = serde_json::from_str(&answer).map_err(|e| format!("Android's answer to {op} makes no sense: {e}"))?;
        match answer.get("error").and_then(Value::as_str) {
            Some(error) => Err(error.to_string()),
            None => Ok(answer.get_mut("value").map(Value::take).unwrap_or_default()),
        }
    }
}

/// `MainActivity.tell`: something happened on the Android side. Its first message, `hello`,
/// installs the activity as the host.
// The virtual machine finds the method by this name, so it can't be mangled.
#[allow(unsafe_code)]
#[unsafe(no_mangle)]
extern "system" fn Java_com_panoramascholarly_psgpdf_MainActivity_tell<'local>(
    mut env: EnvUnowned<'local>,
    activity: JObject<'local>,
    message: JString<'local>,
) {
    env.with_env(|env| -> jni::errors::Result<()> {
        let message = message.try_to_string(env)?;
        let Ok(message) = serde_json::from_str::<Value>(&message) else { return Ok(()) };
        if message.get("event").and_then(Value::as_str) == Some("hello") {
            psg_android::install(Arc::new(Activity { vm: env.get_java_vm()?, object: env.new_global_ref(&activity)? }));
            rustls_platform_verifier::android::init_with_env(env, activity)?;
        } else {
            psg_android::deliver(&message);
        }
        Ok(())
    })
    .resolve::<jni::errors::LogErrorAndDefault>();
}
