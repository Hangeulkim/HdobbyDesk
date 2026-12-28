use hbb_common::{bail, platform::windows::is_windows_version_or_greater, ResultType};

// This string is defined here.
//  https://github.com/rustdesk-org/RustDeskIddDriver/blob/b370aad3f50028b039aad211df60c8051c4a64d6/RustDeskIddDriver/RustDeskIddDriver.inf#LL73C1-L73C40
pub const HDOBBYDESK_IDD_DEVICE_STRING: &'static str = "RustDeskIddDriver Device\0";
pub const ZERO_IDD_DEVICE_STRING: &'static str = "ZeroVDD Virtual Display Adapter\0";

const IDD_IMPL: &str = IDD_IMPL_ZERO;
const IDD_IMPL_HDOBBYDESK: &str = "hdobbydesk_idd";
// Keep the existing wire identifier for older mobile clients.
const IDD_IMPL_ZERO: &str = "amyuni_idd";
const IDD_PLUG_OUT_ALL_INDEX: i32 = -1;

pub fn is_zero_idd() -> bool {
    IDD_IMPL == IDD_IMPL_ZERO
}

pub fn get_cur_device_string() -> &'static str {
    match IDD_IMPL {
        IDD_IMPL_HDOBBYDESK => HDOBBYDESK_IDD_DEVICE_STRING,
        IDD_IMPL_ZERO => ZERO_IDD_DEVICE_STRING,
        _ => "",
    }
}

pub fn is_virtual_display_supported() -> bool {
    #[cfg(target_os = "windows")]
    {
        cfg!(target_arch = "x86_64") && is_windows_version_or_greater(10, 0, 22621, 0, 0)
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn plug_in_headless() -> ResultType<()> {
    match IDD_IMPL {
        IDD_IMPL_HDOBBYDESK => hdobbydesk_idd::plug_in_headless(),
        IDD_IMPL_ZERO => zero_idd::plug_in_headless(),
        _ => bail!("Unsupported virtual display implementation."),
    }
}

pub fn get_platform_additions() -> serde_json::Map<String, serde_json::Value> {
    let mut map = serde_json::Map::new();
    if !crate::platform::windows::is_self_service_running() {
        return map;
    }
    map.insert("idd_impl".into(), serde_json::json!(IDD_IMPL));
    match IDD_IMPL {
        IDD_IMPL_HDOBBYDESK => {
            let virtual_displays = hdobbydesk_idd::get_virtual_displays();
            if !virtual_displays.is_empty() {
                map.insert(
                    "hdobbydesk_virtual_displays".into(),
                    serde_json::json!(virtual_displays),
                );
            }
        }
        IDD_IMPL_ZERO => {
            let c = zero_idd::get_monitor_count();
            if c > 0 {
                map.insert("amyuni_virtual_displays".into(), serde_json::json!(c));
            }
        }
        _ => {}
    }
    map
}

#[inline]
pub fn plug_in_monitor(idx: u32, modes: Vec<virtual_display::MonitorMode>) -> ResultType<()> {
    match IDD_IMPL {
        IDD_IMPL_HDOBBYDESK => hdobbydesk_idd::plug_in_index_modes(idx, modes),
        IDD_IMPL_ZERO => zero_idd::plug_in_monitor(),
        _ => bail!("Unsupported virtual display implementation."),
    }
}

pub fn plug_out_monitor(index: i32, _force_all: bool, _force_one: bool) -> ResultType<()> {
    match IDD_IMPL {
        IDD_IMPL_HDOBBYDESK => {
            let indices = if index == IDD_PLUG_OUT_ALL_INDEX {
                hdobbydesk_idd::get_virtual_displays()
            } else {
                vec![index as _]
            };
            hdobbydesk_idd::plug_out_peer_request(&indices)
        }
        IDD_IMPL_ZERO => zero_idd::reset_all(),
        _ => bail!("Unsupported virtual display implementation."),
    }
}

pub fn plug_in_peer_request(modes: Vec<Vec<virtual_display::MonitorMode>>) -> ResultType<Vec<u32>> {
    match IDD_IMPL {
        IDD_IMPL_HDOBBYDESK => hdobbydesk_idd::plug_in_peer_request(modes),
        IDD_IMPL_ZERO => {
            zero_idd::plug_in_monitor()?;
            Ok(vec![0])
        }
        _ => bail!("Unsupported virtual display implementation."),
    }
}

pub fn plug_out_monitor_indices(
    indices: &[u32],
    _force_all: bool,
    _force_one: bool,
) -> ResultType<()> {
    match IDD_IMPL {
        IDD_IMPL_HDOBBYDESK => hdobbydesk_idd::plug_out_peer_request(indices),
        IDD_IMPL_ZERO => {
            for _idx in indices.iter() {
                zero_idd::reset_all()?;
            }
            Ok(())
        }
        _ => bail!("Unsupported virtual display implementation."),
    }
}

pub fn reset_all() -> ResultType<()> {
    match IDD_IMPL {
        IDD_IMPL_HDOBBYDESK => hdobbydesk_idd::reset_all(),
        IDD_IMPL_ZERO => zero_idd::reset_all(),
        _ => bail!("Unsupported virtual display implementation."),
    }
}

pub mod hdobbydesk_idd {
    use super::windows;
    use hbb_common::{allow_err, bail, lazy_static, log, ResultType};
    use std::{
        collections::{HashMap, HashSet},
        sync::{Arc, Mutex},
    };

    // virtual display index range: 0 - 2 are reserved for headless and other special uses.
    const VIRTUAL_DISPLAY_INDEX_FOR_HEADLESS: u32 = 0;
    const VIRTUAL_DISPLAY_START_FOR_PEER: u32 = 1;
    const VIRTUAL_DISPLAY_MAX_COUNT: u32 = 5;

    lazy_static::lazy_static! {
        static ref VIRTUAL_DISPLAY_MANAGER: Arc<Mutex<VirtualDisplayManager>> =
            Arc::new(Mutex::new(VirtualDisplayManager::default()));
    }

    #[derive(Default)]
    struct VirtualDisplayManager {
        headless_index_name: Option<(u32, String)>,
        peer_index_name: HashMap<u32, String>,
        is_driver_installed: bool,
    }

    impl VirtualDisplayManager {
        fn prepare_driver(&mut self) -> ResultType<()> {
            if !self.is_driver_installed {
                self.install_update_driver()?;
            }
            Ok(())
        }

        fn install_update_driver(&mut self) -> ResultType<()> {
            if let Err(e) = virtual_display::create_device() {
                if !e.to_string().contains("Device is already created") {
                    bail!("Create device failed {}", e);
                }
            }
            // Reboot is not required for this case.
            let mut _reboot_required = false;
            virtual_display::install_update_driver(&mut _reboot_required)?;
            self.is_driver_installed = true;
            Ok(())
        }

        fn plug_in_monitor(index: u32, modes: &[virtual_display::MonitorMode]) -> ResultType<()> {
            if let Err(e) = virtual_display::plug_in_monitor(index) {
                bail!("Plug in monitor failed {}", e);
            }
            if let Err(e) = virtual_display::update_monitor_modes(index, &modes) {
                log::error!("Update monitor modes failed {}", e);
            }
            Ok(())
        }
    }

    pub fn install_update_driver() -> ResultType<()> {
        VIRTUAL_DISPLAY_MANAGER
            .lock()
            .unwrap()
            .install_update_driver()
    }

    #[inline]
    fn get_device_names() -> Vec<String> {
        windows::get_device_names(Some(super::HDOBBYDESK_IDD_DEVICE_STRING))
    }

    pub fn plug_in_headless() -> ResultType<()> {
        let mut manager = VIRTUAL_DISPLAY_MANAGER.lock().unwrap();
        manager.prepare_driver()?;
        let modes = [virtual_display::MonitorMode {
            width: 1920,
            height: 1080,
            sync: 60,
        }];
        let device_names = get_device_names().into_iter().collect();
        VirtualDisplayManager::plug_in_monitor(VIRTUAL_DISPLAY_INDEX_FOR_HEADLESS, &modes)?;
        let device_name = get_new_device_name(&device_names);
        manager.headless_index_name = Some((VIRTUAL_DISPLAY_INDEX_FOR_HEADLESS, device_name));
        Ok(())
    }

    pub fn plug_out_headless() -> bool {
        let mut manager = VIRTUAL_DISPLAY_MANAGER.lock().unwrap();
        if let Some((index, _)) = manager.headless_index_name.take() {
            if let Err(e) = virtual_display::plug_out_monitor(index) {
                log::error!("Plug out monitor failed {}", e);
            }
            true
        } else {
            false
        }
    }

    fn get_new_device_name(device_names: &HashSet<String>) -> String {
        for _ in 0..3 {
            let device_names_af: HashSet<String> = get_device_names().into_iter().collect();
            let diff_names: Vec<_> = device_names_af.difference(&device_names).collect();
            if diff_names.len() == 1 {
                return diff_names[0].clone();
            } else if diff_names.len() > 1 {
                log::error!(
                    "Failed to get diff device names after plugin virtual display, more than one diff names: {:?}",
                    &diff_names
                );
                return "".to_string();
            }
            // Sleep is needed here to wait for the virtual display to be ready.
            std::thread::sleep(std::time::Duration::from_millis(50));
        }
        log::error!("Failed to get diff device names after plugin virtual display",);
        "".to_string()
    }

    pub fn get_virtual_displays() -> Vec<u32> {
        VIRTUAL_DISPLAY_MANAGER
            .lock()
            .unwrap()
            .peer_index_name
            .keys()
            .cloned()
            .collect()
    }

    pub fn plug_in_index_modes(
        idx: u32,
        mut modes: Vec<virtual_display::MonitorMode>,
    ) -> ResultType<()> {
        let mut manager = VIRTUAL_DISPLAY_MANAGER.lock().unwrap();
        manager.prepare_driver()?;
        if !manager.peer_index_name.contains_key(&idx) {
            let device_names = get_device_names().into_iter().collect();
            if modes.is_empty() {
                modes.push(virtual_display::MonitorMode {
                    width: 1920,
                    height: 1080,
                    sync: 60,
                });
            }
            match VirtualDisplayManager::plug_in_monitor(idx, modes.as_slice()) {
                Ok(_) => {
                    let device_name = get_new_device_name(&device_names);
                    manager.peer_index_name.insert(idx, device_name);
                }
                Err(e) => {
                    log::error!("Plug in monitor failed {}", e);
                }
            }
        }
        Ok(())
    }

    pub fn reset_all() -> ResultType<()> {
        if super::is_virtual_display_supported() {
            return Ok(());
        }

        if let Err(e) = plug_out_peer_request(&get_virtual_displays()) {
            log::error!("Failed to plug out virtual displays: {}", e);
        }
        let _ = plug_out_headless();
        Ok(())
    }

    pub fn plug_in_peer_request(
        modes: Vec<Vec<virtual_display::MonitorMode>>,
    ) -> ResultType<Vec<u32>> {
        let mut manager = VIRTUAL_DISPLAY_MANAGER.lock().unwrap();
        manager.prepare_driver()?;

        let mut indices: Vec<u32> = Vec::new();
        for m in modes.iter() {
            for idx in VIRTUAL_DISPLAY_START_FOR_PEER..VIRTUAL_DISPLAY_MAX_COUNT {
                if !manager.peer_index_name.contains_key(&idx) {
                    let device_names = get_device_names().into_iter().collect();
                    match VirtualDisplayManager::plug_in_monitor(idx, m) {
                        Ok(_) => {
                            let device_name = get_new_device_name(&device_names);
                            manager.peer_index_name.insert(idx, device_name);
                            indices.push(idx);
                        }
                        Err(e) => {
                            log::error!("Plug in monitor failed {}", e);
                        }
                    }
                    break;
                }
            }
        }

        Ok(indices)
    }

    pub fn plug_out_peer_request(indices: &[u32]) -> ResultType<()> {
        let mut manager = VIRTUAL_DISPLAY_MANAGER.lock().unwrap();
        for idx in indices.iter() {
            if manager.peer_index_name.contains_key(idx) {
                allow_err!(virtual_display::plug_out_monitor(*idx));
                manager.peer_index_name.remove(idx);
            }
        }
        Ok(())
    }

    pub fn is_virtual_display(name: &str) -> bool {
        let lock = VIRTUAL_DISPLAY_MANAGER.lock().unwrap();
        if let Some((_, device_name)) = &lock.headless_index_name {
            if windows::is_device_name(device_name, name) {
                return true;
            }
        }
        for (_, v) in lock.peer_index_name.iter() {
            if windows::is_device_name(v, name) {
                return true;
            }
        }
        false
    }

    fn change_resolution(index: u32, w: u32, h: u32) -> bool {
        let modes = [virtual_display::MonitorMode {
            width: w,
            height: h,
            sync: 60,
        }];
        match virtual_display::update_monitor_modes(index, &modes) {
            Ok(_) => true,
            Err(e) => {
                log::error!("Update monitor {} modes {:?} failed: {}", index, &modes, e);
                false
            }
        }
    }

    pub fn change_resolution_if_is_virtual_display(name: &str, w: u32, h: u32) -> Option<bool> {
        let lock = VIRTUAL_DISPLAY_MANAGER.lock().unwrap();
        if let Some((index, device_name)) = &lock.headless_index_name {
            if windows::is_device_name(device_name, name) {
                return Some(change_resolution(*index, w, h));
            }
        }

        for (k, v) in lock.peer_index_name.iter() {
            if windows::is_device_name(v, name) {
                return Some(change_resolution(*k, w, h));
            }
        }
        None
    }
}

pub mod zero_idd {
    use super::windows;
    use crate::server::headless_policy;
    use hbb_common::{bail, log, ResultType};
    use serde_json::Value;
    use sha2::{Digest, Sha256};
    use std::{
        fs::{File, OpenOptions},
        os::windows::{fs::OpenOptionsExt, process::CommandExt},
        path::{Path, PathBuf},
        process::Command,
        sync::Mutex,
        time::Duration,
    };
    use winapi::um::winbase::CREATE_NO_WINDOW;
    use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};

    const MSI: &str = r"zerovdd\zerovdd-0.1.5-x64.msi";
    const MSI_HASH: &str = "769fe1d2c927ad1af2fc8c8e10824bed45cd481eac66a09dafc72135a5bc8e6c";
    const CLI_HASH: &str = "0036bbb7f833dba22c76adea1d1053339b5562df48216d4f395701b850b9ba19";
    static OWNED: Mutex<Option<uuid::Uuid>> = Mutex::new(None);
    static SETUP: Mutex<()> = Mutex::new(());

    fn driver_ready() -> bool {
        crate::platform::windows::is_service_running("zerovdd-svc")
            && windows::get_display_drivers().iter()
                .any(|(s, c)| s == super::ZERO_IDD_DEVICE_STRING && *c == 0)
    }

    fn installer() -> ResultType<PathBuf> {
        Ok(std::env::current_exe()?.with_file_name(MSI))
    }

    fn verified(path: &Path, expected: &str) -> ResultType<File> {
        // Hold a read-only share until the child exits to block replacement.
        let mut f = OpenOptions::new().read(true).share_mode(1).open(path)?;
        let mut hash = Sha256::new();
        std::io::copy(&mut f, &mut hash)?;
        if format!("{:x}", hash.finalize()) != expected {
            bail!("Unexpected ZeroVDD file. Check the signed release.");
        }
        Ok(f)
    }

    fn system_path(key: &str, value: &str) -> ResultType<PathBuf> {
        let root: String = RegKey::predef(HKEY_LOCAL_MACHINE).open_subkey(key)?.get_value(value)?;
        let path = PathBuf::from(root);
        if !path.is_absolute() {
            bail!("Invalid Windows path.");
        }
        Ok(path)
    }

    pub fn prepare_on_first_run() -> ResultType<()> {
        use hbb_common::config::LocalConfig;
        const ATTEMPTED: &str = "virtual-display-zero-setup-v1";
        let eligible = super::is_virtual_display_supported()
            && !hbb_common::config::is_disable_installation()
            && installer()?.is_file();
        if headless_policy::should_install(
            eligible,
            eligible && driver_ready(),
            LocalConfig::get_option(ATTEMPTED) == "Y",
        ) {
            LocalConfig::set_option(ATTEMPTED.into(), "Y".into());
            prepare_driver()?;
        }
        Ok(())
    }

    // Windows Installer owns the UAC prompt. Do not elevate the portable host.
    pub fn prepare_driver() -> ResultType<()> {
        if !super::is_virtual_display_supported() || hbb_common::config::is_disable_installation() {
            bail!("Requires enabled installation on Windows 11 22H2 x64 or later.");
        }
        let _guard = SETUP.lock().unwrap();
        if driver_ready() {
            return Ok(());
        }
        let path = installer()?;
        let _lock = verified(&path, MSI_HASH)?;
        let system = system_path(r"SOFTWARE\Microsoft\Windows NT\CurrentVersion", "SystemRoot")?
            .join("System32");
        let status = Command::new(system.join("msiexec.exe"))
            .current_dir(&system)
            .arg("/i").arg(&path)
            .args(["/passive", "/norestart", "ADDLOCAL=MainFeature", "REMOVE=TrayFeature,PathFeature"])
            .status()?;
        if !status.success() {
            bail!("ZeroVDD installation returned {}.", status);
        }
        if !driver_ready() {
            bail!("Check ZeroVDD adapter and service in Windows.");
        }
        Ok(())
    }

    fn control(args: &[&str]) -> ResultType<Value> {
        if !driver_ready() {
            bail!("ZeroVDD service or adapter is unavailable.");
        }
        let dir = system_path(r"SOFTWARE\Microsoft\Windows\CurrentVersion", "ProgramFilesDir")?
            .join("ZeroVDD");
        let cli = dir.join("zerovdd.exe");
        let _lock = verified(&cli, CLI_HASH)?;
        let output = Command::new(&cli).current_dir(&dir)
            .creation_flags(CREATE_NO_WINDOW)
            .arg("display").args(args).arg("--json").output()?;
        if !output.status.success() {
            bail!("ZeroVDD control failed ({})", output.status);
        }
        Ok(serde_json::from_slice(&output.stdout)?)
    }

    pub fn plug_in_headless() -> ResultType<()> {
        // The service owns standby, including automatic departure when a
        // physical monitor wakes. Never race it with a second display.
        if !driver_ready() {
            bail!("ZeroVDD service unavailable. Run Setup-Virtual-Display.cmd locally.");
        }
        Ok(())
    }

    pub fn plug_in_monitor() -> ResultType<()> {
        attach(false)
    }

    fn attach(test: bool) -> ResultType<()> {
        let mut owned = OWNED.lock().unwrap();
        if owned.is_some() || get_monitor_count() != 0 {
            bail!("A virtual display is already active.");
        }
        let id = uuid::Uuid::new_v4();
        let guid = id.to_string();
        let mut args = vec!["add", "1920x1080@60", "--name", "HdobbyDesk", "--guid", &guid, "--extend"];
        if test {
            args.extend(["--lease", "45"]);
        }
        let result = control(&args)?;
        if result["monitor_guid"].as_str() != Some(guid.as_str()) || result["backend"] != "zerovdd-svc" {
            bail!("Unexpected display identity.");
        }
        *owned = Some(id);
        Ok(())
    }

    pub fn reset_all() -> ResultType<()> {
        let mut owned = OWNED.lock().unwrap();
        if let Some(id) = *owned {
            let guid = id.to_string();
            let displays = control(&["list"])?;
            let Some(items) = displays.as_array() else {
                bail!("Invalid ZeroVDD display list.");
            };
            if items.iter().any(|item| item["monitor_guid"] == guid) {
                if windows::get_device_names(None).len() <= get_monitor_count() {
                    bail!("Refusing to disconnect the last display.");
                }
                control(&["remove", "--guid", &guid])?;
            }
            *owned = None;
        }
        Ok(())
    }

    pub fn get_monitor_count() -> usize {
        windows::get_device_names(Some(super::ZERO_IDD_DEVICE_STRING)).len()
    }

    pub fn owns_only_monitor(name: &str) -> bool {
        if !is_my_display(name) || windows::get_device_names(None).len() != 1 {
            return false;
        }
        let devices = match control(&["list"]) {
            Ok(list) => list,
            Err(e) => {
                log::warn!("Cannot identify virtual monitor: {}", e);
                return false;
            }
        };
        let Some([item]) = devices.as_array().map(Vec::as_slice) else {
            return false;
        };
        let own = OWNED.lock().unwrap().map(|id| id.to_string());
        headless_policy::may_fit(
            item["active"].as_bool() == Some(true),
            item["client_name"].as_str(),
            item["monitor_guid"].as_str(),
            own.as_deref(),
        )
    }

    pub fn is_my_display(name: &str) -> bool {
        windows::get_device_names(Some(super::ZERO_IDD_DEVICE_STRING))
            .iter().any(|device| windows::is_device_name(device, name))
    }

    // Explicit local diagnostic. A short lease bounds recovery after a crash.
    pub fn test_display() -> ResultType<()> {
        let before = windows::get_device_names(None);
        if before.is_empty() || get_monitor_count() != 0 {
            bail!("Test requires an existing desktop without ZeroVDD screens.");
        }
        attach(true)?;
        let attached = (0..50).any(|_| {
            std::thread::sleep(Duration::from_millis(100));
            let current = windows::get_device_names(None);
            get_monitor_count() == 1 && before.iter().all(|n| current.contains(n))
        });
        reset_all()?;
        for _ in 0..50 {
            std::thread::sleep(Duration::from_millis(100));
            if attached && get_monitor_count() == 0 && windows::get_device_names(None) == before {
                return Ok(());
            }
        }
        bail!("Virtual display round trip failed.");
    }
}

mod windows {
    use std::ptr::null_mut;
    use winapi::{
        shared::{
            devguid::GUID_DEVCLASS_DISPLAY,
            minwindef::{DWORD, FALSE},
            ntdef::ULONG,
        },
        um::{
            cfgmgr32::{CM_Get_DevNode_Status, CR_SUCCESS},
            cguid::GUID_NULL,
            setupapi::{
                SetupDiEnumDeviceInfo, SetupDiGetClassDevsW, SetupDiGetDeviceRegistryPropertyW,
                SP_DEVINFO_DATA,
            },
            wingdi::{
                DEVMODEW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_MIRRORING_DRIVER,
            },
            winnt::HANDLE,
            winuser::{EnumDisplayDevicesW, EnumDisplaySettingsExW, ENUM_CURRENT_SETTINGS},
        },
    };

    const DIGCF_PRESENT: DWORD = 0x00000002;
    const SPDRP_DEVICEDESC: DWORD = 0x00000000;
    const INVALID_HANDLE_VALUE: HANDLE = -1isize as HANDLE;

    #[inline]
    pub(super) fn is_device_name(device_name: &str, name: &str) -> bool {
        if name.len() == device_name.len() {
            name == device_name
        } else if name.len() > device_name.len() {
            false
        } else {
            &device_name[..name.len()] == name && device_name.as_bytes()[name.len() as usize] == 0
        }
    }

    pub(super) fn get_device_names(device_string: Option<&str>) -> Vec<String> {
        let mut device_names = Vec::new();
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as DWORD;
        let mut i_dev_num = 0;
        loop {
            let result = unsafe { EnumDisplayDevicesW(null_mut(), i_dev_num, &mut dd, 0) };
            if result == 0 {
                break;
            }
            i_dev_num += 1;

            if 0 == (dd.StateFlags & DISPLAY_DEVICE_ACTIVE)
                || (dd.StateFlags & DISPLAY_DEVICE_MIRRORING_DRIVER) > 0
            {
                continue;
            }

            let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
            dm.dmSize = std::mem::size_of::<DEVMODEW>() as _;
            dm.dmDriverExtra = 0;
            let ok = unsafe {
                EnumDisplaySettingsExW(
                    dd.DeviceName.as_ptr(),
                    ENUM_CURRENT_SETTINGS,
                    &mut dm as _,
                    0,
                )
            };
            if ok == FALSE {
                continue;
            }
            if dm.dmPelsHeight == 0 || dm.dmPelsWidth == 0 {
                continue;
            }

            if let (Ok(device_name), Ok(ds)) = (
                String::from_utf16(&dd.DeviceName),
                String::from_utf16(&dd.DeviceString),
            ) {
                if let Some(s) = device_string {
                    if ds.len() >= s.len() && &ds[..s.len()] == s {
                        device_names.push(device_name);
                    }
                } else {
                    device_names.push(device_name);
                }
            }
        }
        device_names
    }

    pub(super) fn get_display_drivers() -> Vec<(String, u32)> {
        let mut display_drivers: Vec<(String, u32)> = Vec::new();

        let device_info_set = unsafe {
            SetupDiGetClassDevsW(
                &GUID_DEVCLASS_DISPLAY,
                null_mut(),
                null_mut(),
                DIGCF_PRESENT,
            )
        };

        if device_info_set == INVALID_HANDLE_VALUE {
            println!(
                "Failed to get device information set. Error: {}",
                std::io::Error::last_os_error()
            );
            return display_drivers;
        }

        let mut device_info_data = SP_DEVINFO_DATA {
            cbSize: std::mem::size_of::<SP_DEVINFO_DATA>() as u32,
            ClassGuid: GUID_NULL,
            DevInst: 0,
            Reserved: 0,
        };

        let mut device_index = 0;
        loop {
            let result = unsafe {
                SetupDiEnumDeviceInfo(device_info_set, device_index, &mut device_info_data)
            };
            if result == 0 {
                break;
            }

            let mut data_type: DWORD = 0;
            let mut required_size: DWORD = 0;

            // Get the required buffer size for the driver description
            let mut buffer;
            unsafe {
                SetupDiGetDeviceRegistryPropertyW(
                    device_info_set,
                    &mut device_info_data,
                    SPDRP_DEVICEDESC,
                    &mut data_type,
                    null_mut(),
                    0,
                    &mut required_size,
                );

                buffer = vec![0; required_size as usize / 2];
                SetupDiGetDeviceRegistryPropertyW(
                    device_info_set,
                    &mut device_info_data,
                    SPDRP_DEVICEDESC,
                    &mut data_type,
                    buffer.as_mut_ptr() as *mut u8,
                    required_size,
                    null_mut(),
                );
            }

            let Ok(driver_description) = String::from_utf16(&buffer) else {
                println!("Failed to convert driver description to string");
                device_index += 1;
                continue;
            };

            let mut status: ULONG = 0;
            let mut problem_number: ULONG = 0;
            // Get the device status and problem number
            let config_ret = unsafe {
                CM_Get_DevNode_Status(
                    &mut status,
                    &mut problem_number,
                    device_info_data.DevInst,
                    0,
                )
            };
            if config_ret != CR_SUCCESS {
                println!(
                    "Failed to get device status. Error: {}",
                    std::io::Error::last_os_error()
                );
                device_index += 1;
                continue;
            }
            display_drivers.push((driver_description, problem_number));
            device_index += 1;
        }
        unsafe { winapi::um::setupapi::SetupDiDestroyDeviceInfoList(device_info_set) };

        display_drivers
    }
}
