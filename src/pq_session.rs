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

// First-use comparison runs inside the existing encrypted, mutually signed
// channel. A known but different fingerprint is never a first-use request.
use hbb_common::tokio;
use tokio::sync::oneshot;
const ENROLL: &[u8] = b"hdobby-pq-v3/enroll/";
const COMPARE: &[u8] = b"hdobby-pq-v3/compare";
const ACCEPT: &[u8] = b"hdobby-pq-v3/match";
const DECLINE: &[u8] = b"hdobby-pq-v3/decline";
const PAIR_MS: u64 = 90_000;

type Prompt = Box<dyn Fn(String, oneshot::Sender<bool>) + Send>;
tokio::task_local! {
    static PROMPT: Prompt;
}

pub(crate) async fn with_prompt<T>(
    prompt: impl Fn(String, oneshot::Sender<bool>) + Send + 'static,
    task: impl std::future::Future<Output = T>,
) -> T {
    PROMPT.scope(Box::new(prompt), task).await
}

fn comparison(host: &[u8], controller: &[u8]) -> String {
    // Both verified proofs sign the fresh transport transcript and role.
    let digest = Sha256::new().chain_update(b"HdobbyDesk/pairing/comparison/v1")
        .chain_update(host).chain_update(controller).finalize();
    hex(&digest[..8]).as_bytes().chunks(4)
        .map(|part| String::from_utf8_lossy(part).to_uppercase())
        .collect::<Vec<_>>().join(" ")
}

async fn pair_receive(stream: &mut Stream) -> ResultType<Vec<u8>> {
    let bytes = timeout(PAIR_MS + 5000, stream.next()).await
        .map_err(|_| anyhow!("Device pairing timed out"))?
        .ok_or_else(|| anyhow!("Pairing closed. Update both devices or use manual PQ pairing."))??;
    Ok(bytes.to_vec())
}

async fn send(stream: &mut Stream, data: &[u8]) -> ResultType<()> {
    timeout(CONNECT_TIMEOUT, stream.send_raw(data.to_vec())).await??;
    Ok(())
}

async fn ask_controller(code: String) -> bool {
    let (tx, rx) = oneshot::channel();
    if PROMPT.try_with(|ask| ask(code, tx)).is_err() {
        return false;
    }
    matches!(timeout(PAIR_MS, rx).await, Ok(Ok(true)))
}

#[cfg(all(not(test), windows))]
fn ask_desktop(code: String) -> bool {
    #[link(name = "Wtsapi32")]
    extern "system" {
        fn WTSSendMessageW(server: *mut std::ffi::c_void, session: u32, title: *mut u16,
            title_bytes: u32, body: *mut u16, body_bytes: u32, style: u32,
            seconds: u32, response: *mut u32, wait: i32) -> i32;
    }
    #[link(name = "kernel32")]
    extern "system" {
        fn WTSGetActiveConsoleSessionId() -> u32;
    }
    use winapi::um::winuser::{IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO};
    let mut title: Vec<u16> = "HdobbyDesk · 새 기기 등록".encode_utf16().collect();
    let mut body: Vec<u16> = format!(
        "접속을 요청한 기기와 아래 번호가 모두 같은가요?\n\n{code}\n\n직접 요청했고 번호가 같을 때만 예를 누르세요.\n이 기기를 기억합니다. 90초 후 자동으로 거절됩니다."
    ).encode_utf16().collect();
    let mut answer = 0;
    // Only the physical console, including when the host is a Windows service.
    unsafe {
        let console = WTSGetActiveConsoleSessionId();
        console != u32::MAX && WTSSendMessageW(std::ptr::null_mut(), console,
            title.as_mut_ptr(), (title.len() * 2) as u32,
            body.as_mut_ptr(), (body.len() * 2) as u32,
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2, 90, &mut answer, 1) != 0
            && answer == IDYES as u32
    }
}

#[cfg(all(not(test), target_os = "macos"))]
fn ask_desktop(code: String) -> bool {
    // The only interpolated value is locally formatted hexadecimal.
    let script = format!(r#"button returned of (display dialog "HdobbyDesk · 새 기기 등록\n\n{code}\n\n직접 요청했고 두 번호가 같을 때만 허용하세요." buttons {{"거절", "허용"}} default button "거절" cancel button "거절" giving up after 90)"#);
    match std::process::Command::new("/usr/bin/osascript").args(["-e", &script]).output() {
        Ok(out) => out.status.success() && String::from_utf8_lossy(&out.stdout).trim() == "허용",
        Err(e) => {
            hbb_common::log::warn!("Cannot display pairing prompt: {}", e);
            false
        }
    }
}

#[cfg(all(not(test), not(any(windows, target_os = "macos"))))]
fn ask_desktop(_: String) -> bool { false }

#[cfg(not(test))]
async fn ask_host(code: String) -> bool {
    static GATE: std::sync::Mutex<Option<std::time::Instant>> = std::sync::Mutex::new(None);
    if !crate::server::AUTHED_CONNS.lock().unwrap().is_empty() { return false; }
    let Ok(task) = tokio::task::spawn_blocking(move || {
        let Ok(mut last) = GATE.try_lock() else { return false };
        if last.is_some_and(|t| t.elapsed().as_secs() < 10) {
            return false;
        }
        *last = Some(std::time::Instant::now());
        ask_desktop(code)
    }).await else { return false };
    task && crate::server::AUTHED_CONNS.lock().unwrap().is_empty()
}

#[cfg(test)]
async fn ask_host(code: String) -> bool { ask_controller(code).await }

fn needs_pairing(expected: &str, actual: &[u8; 32]) -> ResultType<bool> {
    if expected.is_empty() { return Ok(true); }
    verify_expected(expected, actual)?;
    Ok(false)
}

async fn compare_controller(stream: &mut Stream, code: String) -> ResultType<()> {
    // A rejection from the host must also cancel an outstanding UI request.
    let yes = tokio::select! {
        reply = ask_controller(code) => reply,
        _ = stream.next() => bail!("Pairing declined or expired on the host"),
    };
    if !yes {
        send(stream, DECLINE).await?;
        bail!("Pairing cancelled");
    }
    send(stream, ACCEPT).await?;
    if pair_receive(stream).await? != SERVER_FINISHED {
        bail!("Pairing declined or expired on the host");
    }
    Ok(())
}

async fn compare_host(stream: &mut Stream, code: String) -> ResultType<()> {
    send(stream, COMPARE).await?;
    let local = async {
        if !ask_host(code).await { bail!("Local pairing declined"); }
        Ok::<(), hbb_common::anyhow::Error>(())
    };
    let remote = async {
        if pair_receive(stream).await? != ACCEPT { bail!("Controller declined pairing"); }
        Ok::<(), hbb_common::anyhow::Error>(())
    };
    if let Err(e) = tokio::try_join!(local, remote) {
        send(stream, DECLINE).await?;
        return Err(e);
    }
    Ok(())
}

pub(crate) async fn confirm(stream: &mut Stream, keys: Keys, peer: Option<(&str, [u8; 32])>) -> ResultType<()> {
    stream.set_session_keys(secretbox::Key(*keys.send), secretbox::Key(*keys.receive))?;
    if let Some((name, offered)) = peer {
        let remote = receive(stream).await?;
        let (pin, ml) = keys.verify_device(true, &remote).map_err(|e| anyhow!(e))?;
        if ml != offered { bail!("Host proof does not match the signed offer"); }
        #[cfg(not(test))]
        let expected = LocalConfig::get_option_from_file(&slot(name));
        #[cfg(test)]
        let expected = if name == "local-test-peer" || name == "fixture" { host_fingerprint()? } else { String::new() };
        let first = needs_pairing(&expected, &pin)?;
        let local = proof(&keys, false)?;
        if first {
            send(stream, &[ENROLL, &local].concat()).await?;
        } else {
            send(stream, &local).await?;
        }
        let reply = if first { pair_receive(stream).await? } else { receive(stream).await? };
        if reply == COMPARE {
            #[cfg(not(test))]
            if !hdobby_pq::has_platform_proof(&remote) || !hdobby_pq::has_platform_proof(&local) {
                bail!("Hardware device proof required for first-use pairing");
            }
            compare_controller(stream, comparison(&remote, &local)).await?;
            #[cfg(not(test))]
            if first { enroll(name, &hex(&pin))?; }
        } else if first || reply != SERVER_FINISHED {
            bail!("Update both devices or use manual PQ pairing.");
        }
    } else {
        let local = proof(&keys, true)?;
        send(stream, &local).await?;
        let bytes = receive(stream).await?;
        let enrollment = bytes.strip_prefix(ENROLL);
        let remote = enrollment.unwrap_or(&bytes);
        let (pin, _) = keys.verify_device(false, remote).map_err(|e| anyhow!(e))?;
        #[cfg(not(test))]
        let known = Config::get_option(&client_slot(&hex(&pin))) == "Y";
        #[cfg(test)]
        let known = hex(&pin) == host_fingerprint()?;
        if enrollment.is_some() || !known {
            #[cfg(not(test))]
            if !hdobby_pq::has_platform_proof(remote) || !hdobby_pq::has_platform_proof(&local) {
                bail!("Hardware device proof required for first-use pairing");
            }
            compare_host(stream, comparison(&local, remote)).await?;
            #[cfg(not(test))]
            if !known {
                let key = client_slot(&hex(&pin));
                Config::set_option(key.clone(), "Y".into());
                if Config::get_option(&key) != "Y" {
                    bail!("Could not authorize controller");
                }
            }
        }
        send(stream, SERVER_FINISHED).await?;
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
    assert_eq!(needs_pairing("", &actual).unwrap(), true);
    assert_eq!(needs_pairing(&hex(&actual), &actual).unwrap(), false);
    assert!(needs_pairing(&hex(&[6; 32]), &actual).is_err());
    assert!(verify_expected("", &actual).is_err());
    assert!(verify_expected(&hex(&[6; 32]), &actual).is_err());
    assert!(verify_expected(&hex(&actual), &actual).is_ok());
}
