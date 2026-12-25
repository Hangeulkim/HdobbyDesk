//! Mandatory peer authentication for ID and certificate-pinned TLS sessions.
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

use hbb_common::config::{Config, LocalConfig};
use sha2::{Digest, Sha256};

fn local_seed() -> ResultType<[u8; 32]> {
    let (sk, _) = Config::get_key_pair();
    sk.get(..32).and_then(|v| v.try_into().ok()).ok_or_else(|| anyhow!("Missing host identity"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn host_fingerprint() -> ResultType<String> {
    Ok(hex(&hdobby_pq::fingerprint(&local_seed()?).map_err(|e| anyhow!(e))?))
}

// Separate namespace: never silently promote legacy first-use pins.
fn slot(peer: &str) -> String {
    format!("verified-pq-{}", hex(&Sha256::digest(peer.as_bytes())))
}

pub(crate) fn enroll(peer: &str, value: &str) -> ResultType<()> {
    static LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());
    let _guard = LOCK.lock().map_err(|_| anyhow!("Pairing unavailable"))?;
    let pin = value.trim().to_ascii_lowercase();
    if peer.is_empty() || peer.len() > 512 || pin.len() != 64 || !pin.bytes().all(|c| c.is_ascii_hexdigit()) {
        bail!("Enter the peer ID or address and the full 64-digit host fingerprint");
    }
    let name = slot(peer);
    let old = LocalConfig::get_option_from_file(&name);
    if !old.is_empty() && old != pin {
        bail!("Host identity changed. Existing pairing preserved.");
    }
    LocalConfig::set_option(name.clone(), pin.clone());
    if LocalConfig::get_option_from_file(&name) != pin {
        bail!("Could not persist host fingerprint");
    }
    Ok(())
}

pub(crate) fn verify(peer: &str, actual: &[u8; 32]) -> ResultType<()> {
    let expected = LocalConfig::get_option_from_file(&slot(peer));
    verify_expected(&expected, actual)
}

fn verify_expected(expected: &str, actual: &[u8; 32]) -> ResultType<()> {
    if expected != hex(actual) {
        bail!("Missing or mismatched host fingerprint. Verify the host using PQ pairing.");
    }
    Ok(())
}

// Dedicated context inside TLS. No ID registration or server credentials needed.
const DIRECT: &str = "HdobbyDesk/direct-tls/v2";

pub(crate) async fn direct_host(stream: &mut Stream) -> ResultType<()> {
    let (offer, pending) = hdobby_pq::offer(DIRECT, &[0; 32], &local_seed()?).map_err(|e| anyhow!(e))?;
    timeout(CONNECT_TIMEOUT, stream.send_raw(offer)).await??;
    let response = timeout(CONNECT_TIMEOUT, stream.next()).await?
        .ok_or_else(|| anyhow!("Missing direct response"))??;
    let keys = pending.finish(&response).map_err(|e| anyhow!(e))?;
    confirm(stream, keys, true).await
}

pub(crate) async fn direct_client(stream: &mut Stream, peer: &str) -> ResultType<()> {
    let offer = timeout(CONNECT_TIMEOUT, stream.next()).await?
        .ok_or_else(|| anyhow!("Missing direct offer"))??;
    let (response, keys, pin) = hdobby_pq::respond(DIRECT, &[0; 32], &offer).map_err(|e| anyhow!(e))?;
    verify(peer, &pin)?;
    timeout(CONNECT_TIMEOUT, stream.send_raw(response)).await??;
    confirm(stream, keys, false).await
}

#[test]
fn requires_explicit_matching_pin() {
    let actual = [5; 32];
    assert!(verify_expected("", &actual).is_err());
    assert!(verify_expected(&hex(&[6; 32]), &actual).is_err());
    assert!(verify_expected(&hex(&actual), &actual).is_ok());
}
