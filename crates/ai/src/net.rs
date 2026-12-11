//! Requests through a transport the app provides. This crate opens no sockets itself: the
//! desktop app passes its HTTP client, and headless hosts (the automation tools behind
//! `pdfcraft-cli`, whose batch path promises never to reach the network) have none unless one is
//! given to them.

use crate::Error;
use crate::provider::Profile;
use crate::wire::{self, HttpCall, Reply, Request};

/// Sends a call and returns the status and body of whatever came back, success or not. It must
/// not follow redirects (they would carry the key elsewhere) and should cap the body at
/// [`crate::MAX_REPLY_BYTES`].
pub type Transport = dyn Fn(&HttpCall) -> Sent + Send + Sync;

/// What a transport returns: the status and body, or why nothing came back.
pub type Sent = Result<(u16, String), Error>;

/// Send a chat request and read the reply.
pub fn chat(profile: &Profile, key: Option<&str>, request: &Request, send: &dyn Fn(&HttpCall) -> Sent) -> Result<Reply, Error> {
    let call = wire::chat_call(profile, key, request)?;
    let (status, body) = send(&call).map_err(|e| without_key(e, key))?;
    wire::parse_chat(profile.wire, status, &body).map_err(|e| without_key(e, key))
}

/// List the provider's models.
pub fn models(profile: &Profile, key: Option<&str>, send: &dyn Fn(&HttpCall) -> Sent) -> Result<Vec<String>, Error> {
    let call = wire::models_call(profile, key)?;
    let (status, body) = send(&call).map_err(|e| without_key(e, key))?;
    wire::parse_models(profile.wire, status, &body).map_err(|e| without_key(e, key))
}

/// `error` with the key taken out of its message. Some services quote the key they refused in
/// their error, and these messages are shown, copied and logged; the key never is.
pub fn without_key(error: Error, key: Option<&str>) -> Error {
    let Some(key) = key.map(str::trim).filter(|k| k.chars().count() >= 4) else { return error };
    let scrub = |text: String| if text.contains(key) { text.replace(key, "<redacted>") } else { text };
    match error {
        Error::Provider { status, message } => Error::Provider { status, message: scrub(message) },
        Error::Network(m) => Error::Network(scrub(m)),
        Error::Reply(m) => Error::Reply(scrub(m)),
        Error::Config(m) => Error::Config(scrub(m)),
        Error::Keychain(m) => Error::Keychain(scrub(m)),
        other => other,
    }
}
