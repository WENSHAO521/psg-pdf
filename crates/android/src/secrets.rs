//! The AI assistant's API keys, kept encrypted under a key that never leaves Android's keystore.

use serde_json::{Value, json};

/// Keeps `secret` under `id`.
///
/// # Errors
/// When the keystore refused; nothing was kept.
pub fn save(id: &str, secret: &str) -> Result<(), String> {
    crate::request("secret_save", &json!({ "id": id, "secret": secret })).map(|_| ())
}

/// The secret kept under `id`, if there is one.
///
/// # Errors
/// When there is one that can't be read.
pub fn load(id: &str) -> Result<Option<String>, String> {
    let answer = crate::request("secret_load", &json!({ "id": id }))?;
    Ok(answer.get("secret").and_then(Value::as_str).map(str::to_string))
}

/// Forgets the secret kept under `id`; not an error when there is none.
///
/// # Errors
/// When it couldn't be removed.
pub fn delete(id: &str) -> Result<(), String> {
    crate::request("secret_delete", &json!({ "id": id })).map(|_| ())
}
