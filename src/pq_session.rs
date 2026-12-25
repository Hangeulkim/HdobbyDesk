//! Mandatory peer authentication for ID and certificate-pinned TLS sessions.
use hbb_common::{
    anyhow::anyhow, bail, config::CONNECT_TIMEOUT, sodiumoxide::crypto::secretbox, timeout,
    ResultType, Stream,
};
use hdobby_pq::{Keys, SERVER_FINISHED};

#[cfg(all(windows, not(test)))]
#[path = "pq_platform.rs"]
mod platform;
#[cfg(all(any(target_os = "android", target_os = "macos"), not(test)))]
#[path = "pq_mobile.rs"]
mod platform;

fn platform_key() -> ResultType<Vec<u8>> {
    #[cfg(all(any(windows, target_os = "android", target_os = "macos"), not(test)))]
    return Ok(platform::Platform::open()?.public.to_vec());
    #[cfg(any(not(any(windows, target_os = "android", target_os = "macos")), test))]
    Ok(Vec::new())
}

fn proof(keys: &Keys, host: bool) -> ResultType<Vec<u8>> {
    let public = platform_key()?;
    let (mut bytes, _challenge) = keys.prove(host, &local_seed()?, &public).map_err(|e| anyhow!(e))?;
    #[cfg(all(any(windows, target_os = "android", target_os = "macos"), not(test)))]
    bytes.extend_from_slice(&platform::Platform::open()?.sign(&_challenge)?);
    Ok(bytes)
}

async fn receive(stream: &mut Stream) -> ResultType<Vec<u8>> {
    let bytes = timeout(CONNECT_TIMEOUT, stream.next()).await?
        .ok_or_else(|| anyhow!("Peer closed during device authentication"))??;
    Ok(bytes.to_vec())
}

pub(crate) async fn confirm(stream: &mut Stream, keys: Keys, peer: Option<(&str, [u8; 32])>) -> ResultType<()> {
    stream.set_session_keys(secretbox::Key(*keys.send), secretbox::Key(*keys.receive))?;
    if let Some((name, offered)) = peer {
        let remote = receive(stream).await?;
        let (pin, ml) = keys.verify_device(true, &remote).map_err(|e| anyhow!(e))?;
        if ml != offered { bail!("Host proof does not match the signed offer"); }
        verify(name, &pin)?;
        timeout(CONNECT_TIMEOUT, stream.send_raw(proof(&keys, false)?)).await??;
        if receive(stream).await? != SERVER_FINISHED {
            bail!("Device authorization failed");
        }
    } else {
        timeout(CONNECT_TIMEOUT, stream.send_raw(proof(&keys, true)?)).await??;
        let remote = receive(stream).await?;
        let (pin, _) = keys.verify_device(false, &remote).map_err(|e| anyhow!(e))?;
        #[cfg(not(test))]
        if Config::get_option(&client_slot(&hex(&pin))) != "Y" {
            bail!("Controller fingerprint is not authorized on this host");
        }
        #[cfg(test)]
        verify("fixture", &pin)?;
        timeout(CONNECT_TIMEOUT, stream.send_raw(SERVER_FINISHED.to_vec())).await??;
    }
    Ok(())
}

pub(crate) fn client_slot(pin: &str) -> String {
    format!("pq-controller-{pin}")
}

use hbb_common::config::{Config, LocalConfig};
use sha2::{Digest, Sha256};

#[cfg(test)]
pub(crate) fn local_seed() -> ResultType<[u8; 32]> { Ok([19; 32]) }

#[cfg(not(test))]
pub(crate) fn local_seed() -> ResultType<[u8; 32]> {
    let (sk, _) = Config::get_key_pair();
    sk.get(..32).and_then(|v| v.try_into().ok()).ok_or_else(|| anyhow!("Missing host identity"))
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

pub(crate) fn host_fingerprint() -> ResultType<String> {
    let ml = hdobby_pq::fingerprint(&local_seed()?).map_err(|e| anyhow!(e))?;
    Ok(hex(&hdobby_pq::device_pin(&ml, &platform_key()?)))
}

// Separate namespace: never silently promote legacy first-use pins.
fn slot(peer: &str) -> String {
    format!("verified-pq-{}", hex(&Sha256::digest(peer.as_bytes())))
}

pub(crate) fn paired(peer: &str) -> bool {
    LocalConfig::get_option_from_file(&slot(peer)).len() == 64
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
    #[cfg(not(test))]
    let expected = LocalConfig::get_option_from_file(&slot(peer));
    #[cfg(test)]
    let expected = if matches!(peer, "fixture" | "local-test-peer") { host_fingerprint()? } else { String::new() };
    verify_expected(&expected, actual)
}

fn verify_expected(expected: &str, actual: &[u8; 32]) -> ResultType<()> {
    if expected != hex(actual) {
        bail!("Missing or mismatched host fingerprint. Verify the host using PQ pairing.");
    }
    Ok(())
}

// Dedicated context inside TLS. No ID registration or server credentials needed.
const DIRECT: &str = "HdobbyDesk/direct-tls/v3";

pub(crate) async fn direct_host(stream: &mut Stream) -> ResultType<()> {
    let (offer, pending) = hdobby_pq::offer(DIRECT, &[0; 32], &local_seed()?).map_err(|e| anyhow!(e))?;
    timeout(CONNECT_TIMEOUT, stream.send_raw(offer)).await??;
    let response = timeout(CONNECT_TIMEOUT, stream.next()).await?
        .ok_or_else(|| anyhow!("Missing direct response"))??;
    let keys = pending.finish(&response).map_err(|e| anyhow!(e))?;
    confirm(stream, keys, None).await
}

pub(crate) async fn direct_client(stream: &mut Stream, peer: &str) -> ResultType<()> {
    let offer = timeout(CONNECT_TIMEOUT, stream.next()).await?
        .ok_or_else(|| anyhow!("Missing direct offer"))??;
    let (response, keys, pin) = hdobby_pq::respond(DIRECT, &[0; 32], &offer).map_err(|e| anyhow!(e))?;
    timeout(CONNECT_TIMEOUT, stream.send_raw(response)).await??;
    confirm(stream, keys, Some((peer, pin))).await
}

#[test]
fn requires_explicit_matching_pin() {
    let actual = [5; 32];
    assert!(verify_expected("", &actual).is_err());
    assert!(verify_expected(&hex(&[6; 32]), &actual).is_err());
    assert!(verify_expected(&hex(&actual), &actual).is_ok());
}
