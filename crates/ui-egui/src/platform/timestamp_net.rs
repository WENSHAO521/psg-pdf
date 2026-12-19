//! The desktop app's transport for timestamp servers (RFC 3161 over HTTP, RFC 3161 §3.4): one
//! POST of the DER request, the DER response back. The engine and the sign crate open no sockets.

use std::time::Duration;

/// How long a timestamp server may take to answer, start to finish.
const TIMEOUT_SECS: u64 = 60;
/// The most of an answer read: a timestamp token with its certificates is a few kilobytes.
const MAX_REPLY_BYTES: u64 = 1 << 20;

/// Send `request` to the timestamp server at `url` and return its answer's body.
pub(crate) fn send(url: &str, request: &[u8]) -> Result<Vec<u8>, String> {
    let agent = ureq::Agent::config_builder()
        // The OS checks certificate chains, as the updater's requests do.
        .tls_config(ureq::tls::TlsConfig::builder().root_certs(ureq::tls::RootCerts::PlatformVerifier).build())
        .proxy(ureq::Proxy::try_from_env())
        .timeout_connect(Some(Duration::from_secs(20)))
        .timeout_global(Some(Duration::from_secs(TIMEOUT_SECS)))
        .http_status_as_error(false)
        // The request goes to the address the user gave, and nowhere else.
        .max_redirects(0)
        .max_redirects_will_error(false)
        .user_agent(format!("{}/{}", crate::brand::APP_NAME.replace(' ', "-"), env!("CARGO_PKG_VERSION")))
        .build()
        .new_agent();
    let mut response = agent
        .post(url)
        .header("Content-Type", "application/timestamp-query")
        .header("Accept", "application/timestamp-reply")
        .send(request)
        .map_err(|e| message(&e))?;
    let status = response.status().as_u16();
    if status != 200 {
        return Err(if (300..400).contains(&status) {
            format!("answered {status} and sent the request elsewhere; give the address it moved to")
        } else {
            format!("answered {status}")
        });
    }
    response.body_mut().with_config().limit(MAX_REPLY_BYTES).read_to_vec().map_err(|e| message(&e))
}

fn message(e: &ureq::Error) -> String {
    match e {
        ureq::Error::Timeout(_) => "took too long to answer".into(),
        ureq::Error::HostNotFound => "its host name was not found".into(),
        ureq::Error::ConnectionFailed => "couldn't be reached".into(),
        ureq::Error::BodyExceedsLimit(_) => "sent an answer far longer than a timestamp".into(),
        other => other.to_string(),
    }
}
