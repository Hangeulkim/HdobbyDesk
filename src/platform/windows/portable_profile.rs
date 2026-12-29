//! Only explicitly packaged portable builds use a folder-local profile.
use super::{acl, is_installed, is_root, Config};
use hbb_common::{anyhow::anyhow, bail, ResultType};
use std::{env, fs, os::windows::fs::MetadataExt, path::Path};

fn check_folder(dir: &Path) -> ResultType<()> {
    let meta = fs::symlink_metadata(dir)?;
    if !meta.is_dir() || meta.file_attributes() & 0x400 != 0 {
        bail!("Use a local folder without links or junctions");
    }
    Ok(())
}

fn confirm_move(destination: &Path) -> bool {
    use winapi::um::winuser::{MessageBoxW, IDYES, MB_DEFBUTTON2, MB_ICONQUESTION, MB_YESNO};
    let title: Vec<u16> = "HdobbyDesk · 포터블 설정 이동\0".encode_utf16().collect();
    let text: Vec<u16> = format!(
        "기존 프로그램을 종료한 후 진행하세요.\n접속 기록과 비밀번호, 기기 설정을 아래 폴더로 옮길까요?\n\n{}\n\n본인만 사용하는 폴더일 때만 예를 누르세요. 아니요를 누르면 이동 없이 종료합니다.\0",
        destination.display()
    ).encode_utf16().collect();
    // SAFETY: the strings are NUL-terminated and live until the dialog returns.
    unsafe {
        MessageBoxW(
            std::ptr::null_mut(),
            text.as_ptr(),
            title.as_ptr(),
            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
        ) == IDYES
    }
}

pub(crate) fn init_portable_profile() -> ResultType<()> {
    if Config::portable_dir().get().is_some() || is_root() {
        return Ok(());
    }
    let exe = env::current_exe()?;
    let bundle = exe
        .parent()
        .ok_or_else(|| anyhow!("Missing program directory"))?;
    if !bundle.join("HdobbyDesk.portable").try_exists()? || is_installed() {
        return Ok(());
    }
    if env::args_os().skip(1).any(|a| {
        matches!(
            a.to_str(),
            Some("--install" | "--silent-install" | "--uninstall" | "--update" | "--service")
        )
    }) {
        return Ok(());
    }
    let launcher = env::var_os("HDOBBYDESK_PORTABLE_LAUNCHER").map(std::path::PathBuf::from);
    let parent = match launcher.as_deref() {
        Some(path) if path.is_absolute() => {
            path.parent().ok_or_else(|| anyhow!("Invalid launcher"))?
        }
        Some(_) => bail!("Expected an absolute launcher path"),
        None => bundle,
    };
    check_folder(parent)?;
    let root = parent.join("HdobbyDesk-data");
    let target = root.join("config");
    let old = Config::path("HdobbyDesk.toml")
        .parent()
        .ok_or_else(|| anyhow!("Missing profile directory"))?
        .to_owned();
    if !old.is_absolute() {
        bail!("Cannot locate the previous profile");
    }
    if root.starts_with(&old) {
        bail!("Move the portable program outside the old configuration");
    }
    let migrate = !target.try_exists()? && old.join("HdobbyDesk.toml").try_exists()?;
    if migrate {
        check_folder(&old)?;
        if env::args_os().len() != 1 || !confirm_move(&target) {
            bail!("Start the portable app interactively to move existing settings");
        }
    }
    if !root.try_exists()? {
        fs::create_dir(&root)?;
    }
    check_folder(&root)?;
    acl::protect_portable_profile(&root)?;
    if migrate {
        // A rename cannot merge profiles or leave behind a partial copy.
        fs::rename(&old, &target).map_err(|e| {
            anyhow!("Close the old app and move the config folder on the same drive: {e}")
        })?;
    } else if !target.try_exists()? {
        fs::create_dir(&target)?;
    }
    check_folder(&target)?;
    acl::protect_portable_profile(&target)?;
    let logs = root.join("log");
    if logs.try_exists()? {
        check_folder(&logs)?;
    }
    Config::portable_dir()
        .set(target)
        .map_err(|_| anyhow!("Profile already selected"))?;
    Ok(())
}
