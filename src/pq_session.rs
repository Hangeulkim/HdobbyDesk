//! ID-based sessions only. The direct, certificate-pinned TLS transport is separate.
use hbb_common::{
    anyhow::anyhow, bail, config::CONNECT_TIMEOUT, sodiumoxide::crypto::secretbox, timeout,
    ResultType, Stream,
};
use hdobby_pq::{Keys, CLIENT_FINISHED, SERVER_FINISHED};

pub(crate) async fn confirm(stream: &mut Stream, keys: Keys, host: bool) -> ResultType<()> {
    stream.set_session_keys(secretbox::Key(*keys.send), secretbox::Key(*keys.receive))?;
    let (local, remote) = if host {
        (SERVER_FINISHED, CLIENT_FINISHED)
    } else {
        (CLIENT_FINISHED, SERVER_FINISHED)
    };
    if !host {
        timeout(CONNECT_TIMEOUT, stream.send_raw(local.to_vec())).await??;
    }
    let bytes = timeout(CONNECT_TIMEOUT, stream.next())
        .await?
        .ok_or_else(|| anyhow!("Peer closed during key confirmation"))??;
    if bytes.as_ref() != remote {
        bail!("Hybrid session key confirmation failed");
    }
    if host {
        timeout(CONNECT_TIMEOUT, stream.send_raw(local.to_vec())).await??;
    }
    Ok(())
}

// Only enroll after the server-certified Ed25519 signature, ML-DSA signature,
// and encrypted proof of possession have all been checked. Never auto-replace.
#[cfg(not(test))]
pub(crate) fn pin(authority: &[u8], peer: &str, fingerprint: &[u8; 32]) -> ResultType<()> {
    use hbb_common::config::LocalConfig;
    use sha2::{Digest, Sha256};
    static ENROLL: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = ENROLL
        .lock()
        .map_err(|_| anyhow!("Host pin lock unavailable"))?;
    let name = format!(
        "pq-host-{:x}",
        Sha256::new()
            .chain_update(authority)
            .chain_update(peer.as_bytes())
            .finalize()
    );
    let expected = crate::common::encode64(fingerprint);
    let previous = LocalConfig::get_option(&name);
    if previous.is_empty() {
        LocalConfig::set_option(name.clone(), expected.clone());
    }
    if LocalConfig::get_option_from_file(&name) != expected
        || (!previous.is_empty() && previous != expected)
    {
        bail!("ML-DSA host identity changed or could not be persisted");
    }
    Ok(())
}
