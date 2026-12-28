use hbb_common::{bail, platform::windows::is_windows_version_or_greater, ResultType};

// This string is defined here.
//  https://github.com/rustdesk-org/RustDeskIddDriver/blob/b370aad3f50028b039aad211df60c8051c4a64d6/RustDeskIddDriver/RustDeskIddDriver.inf#LL73C1-L73C40
pub const HDOBBYDESK_IDD_DEVICE_STRING: &'static str = "RustDeskIddDriver Device\0";
pub const MTT_IDD_DEVICE_STRING: &'static str = "Virtual Display Driver\0";

const IDD_IMPL: &str = IDD_IMPL_MTT;
const IDD_IMPL_HDOBBYDESK: &str = "hdobbydesk_idd";
// Keep the existing wire identifier for older mobile clients.
const IDD_IMPL_MTT: &str = "amyuni_idd";
const IDD_PLUG_OUT_ALL_INDEX: i32 = -1;

pub fn is_mtt_idd() -> bool {
    IDD_IMPL == IDD_IMPL_MTT
}

pub fn get_cur_device_string() -> &'static str {
    match IDD_IMPL {
        IDD_IMPL_HDOBBYDESK => HDOBBYDESK_IDD_DEVICE_STRING,
        IDD_IMPL_MTT => MTT_IDD_DEVICE_STRING,
        _ => "",
    }
}

pub fn is_virtual_display_supported() -> bool {
    #[cfg(target_os = "windows")]
    {
        is_windows_version_or_greater(10, 0, 19041, 0, 0)
    }
    #[cfg(not(target_os = "windows"))]
    {
        false
    }
}

pub fn plug_in_headless() -> ResultType<()> {
    match IDD_IMPL {
        IDD_IMPL_HDOBBYDESK => hdobbydesk_idd::plug_in_headless(),
        IDD_IMPL_MTT => mtt_idd::plug_in_headless(),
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
        IDD_IMPL_MTT => {
            let c = mtt_idd::get_monitor_count();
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
        IDD_IMPL_MTT => mtt_idd::plug_in_monitor(),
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
        IDD_IMPL_MTT => mtt_idd::reset_all(),
        _ => bail!("Unsupported virtual display implementation."),
    }
}

pub fn plug_in_peer_request(modes: Vec<Vec<virtual_display::MonitorMode>>) -> ResultType<Vec<u32>> {
    match IDD_IMPL {
        IDD_IMPL_HDOBBYDESK => hdobbydesk_idd::plug_in_peer_request(modes),
        IDD_IMPL_MTT => {
            mtt_idd::plug_in_monitor()?;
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
        IDD_IMPL_MTT => {
            for _idx in indices.iter() {
                mtt_idd::reset_all()?;
            }
            Ok(())
        }
        _ => bail!("Unsupported virtual display implementation."),
    }
}

pub fn reset_all() -> ResultType<()> {
    match IDD_IMPL {
        IDD_IMPL_HDOBBYDESK => hdobbydesk_idd::reset_all(),
        IDD_IMPL_MTT => mtt_idd::reset_all(),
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

pub mod mtt_idd {
    use super::windows;
    use crate::platform::win_device;
    use hbb_common::{bail, log, ResultType};
    use std::{sync::Mutex, time::Duration};
    use winapi::um::{
        wingdi::{
            DEVMODEW, DISPLAY_DEVICEW, DISPLAY_DEVICE_ACTIVE, DISPLAY_DEVICE_MIRRORING_DRIVER,
            DM_PELSHEIGHT, DM_PELSWIDTH, DM_POSITION,
        },
        winuser::{
            ChangeDisplaySettingsExW, EnumDisplayDevicesW, CDS_UPDATEREGISTRY, DISP_CHANGE_SUCCESSFUL,
        },
    };

    const INF_PATH: &str = r"mttvdd\MttVDD.inf";
    const HARDWARE_ID: &str = r"Root\MttVDD";
    // Only detach outputs activated by this process. The adapter may be shared.
    static OWNED: Mutex<Option<String>> = Mutex::new(None);
    static LOCK: Mutex<()> = Mutex::new(());

    fn driver_ready() -> bool {
        windows::get_display_drivers().iter()
            .any(|(s, c)| s == super::MTT_IDD_DEVICE_STRING && *c == 0)
    }

    pub fn prepare_on_first_run() -> ResultType<()> {
        use crate::server::headless_policy::{provision, Provision};
        use hbb_common::config::LocalConfig;
        const ATTEMPTED: &str = "virtual-display-mtt-setup-attempted-v1";
        let exe = std::env::current_exe()?;
        let Some(dir) = exe.parent() else {
            bail!("Missing application directory.");
        };
        let eligible = cfg!(target_arch = "x86_64")
            && super::is_virtual_display_supported()
            && dir.join(INF_PATH).is_file()
            && !hbb_common::config::is_disable_installation();
        let attempted = LocalConfig::get_option(ATTEMPTED) == "Y";
        let check = eligible && !attempted;
        let action = provision(
            eligible,
            check && driver_ready(),
            attempted,
            check && crate::platform::is_elevated(None)?,
        );
        if action == Provision::Skip {
            return Ok(());
        }
        // Keep this in the launching user's profile even if UAC uses a
        // different admin account. Manual setup always remains available.
        LocalConfig::set_option(ATTEMPTED.into(), "Y".into());
        if action == Provision::Install {
            return prepare_driver();
        }
        if !crate::platform::elevate("--prepare-virtual-display")? {
            log::info!("Driver setup skipped. Run Setup-Virtual-Display.cmd to retry.");
        }
        Ok(())
    }

    /// Local setup only. An authenticated remote session may activate the
    /// installed adapter, but must never trigger an elevation prompt.
    pub fn prepare_driver() -> ResultType<()> {
        if !super::is_virtual_display_supported() || !cfg!(target_arch = "x86_64") {
            bail!("Requires Windows x64 build 19041 or later.");
        }
        if !crate::platform::is_elevated(None)? {
            bail!("Run --install-virtual-display as administrator.");
        }
        let _guard = LOCK.lock().unwrap();
        if driver_ready() {
            return Ok(());
        }
        let exe = std::env::current_exe()?;
        let Some(root) = exe.parent() else {
            bail!("Missing application directory.");
        };
        let dir = root.join("mttvdd");
        use sha2::{Digest, Sha256};
        for (file, expected) in [
            ("MttVDD.inf", "2cb2bbf71a3174bc37e5e12be245eb8b767b6b3aac0ab2b36da55ccc61f943b9"),
            ("MttVDD.cat", "ee3501e3120210e16cf198b57cac55b23f4ad41a58f597199d99c47d6a5f5ac8"),
            ("MttVDD.dll", "b0e39e6ea01171f1dca7b047d09100400f40883ce6a4fe1b37eb80ac095d7828"),
        ] {
            let bytes = std::fs::read(dir.join(file))?;
            if format!("{:x}", Sha256::digest(bytes)) != expected {
                bail!("Driver integrity check failed for {}", file);
            }
        }
        let mut reboot = false;
        let inf = root.join(INF_PATH);
        unsafe { win_device::install_driver(&inf.to_string_lossy(), HARDWARE_ID, &mut reboot)? };
        if reboot {
            bail!("Windows requires a restart to finish driver setup.");
        }
        for _ in 0..60 {
            if driver_ready() && !outputs().is_empty() {
                // MttVDD exposes an output on installation. Leave the desktop
                // on its existing monitor when one is available.
                if let [(name, true)] = outputs().as_slice() {
                    if has_other_screen(name) {
                        switch(name, false)?;
                    }
                }
                return Ok(());
            }
            std::thread::sleep(Duration::from_millis(100));
        }
        bail!("Adapter not ready. Check Device Manager and restart Windows.");
    }

    fn matches_driver(dd: &DISPLAY_DEVICEW) -> bool {
        use crate::server::headless_policy::is_mtt_adapter;
        use winreg::{enums::HKEY_LOCAL_MACHINE, RegKey};
        if is_mtt_adapter(&String::from_utf16_lossy(&dd.DeviceID)) {
            return true;
        }
        // Some root-enumerated devices expose only ROOT\DISPLAY\xxxx here.
        let key = String::from_utf16_lossy(&dd.DeviceKey).to_ascii_lowercase();
        let Some(path) = key.trim_end_matches('\0').strip_prefix(r"\registry\machine\") else {
            return false;
        };
        match RegKey::predef(HKEY_LOCAL_MACHINE)
            .open_subkey(path)
            .and_then(|k| k.get_value::<String, _>("MatchingDeviceId"))
        {
            Ok(id) => is_mtt_adapter(&id),
            Err(e) => {
                log::debug!("Cannot confirm virtual display hardware ID: {}", e);
                false
            }
        }
    }

    // Include disconnected outputs, unlike the active display enumeration.
    fn outputs() -> Vec<(String, bool)> {
        let mut list = Vec::new();
        let mut dd: DISPLAY_DEVICEW = unsafe { std::mem::zeroed() };
        dd.cb = std::mem::size_of::<DISPLAY_DEVICEW>() as _;
        let mut index = 0;
        while unsafe { EnumDisplayDevicesW(std::ptr::null(), index, &mut dd, 0) } != 0 {
            index += 1;
            if dd.StateFlags & DISPLAY_DEVICE_MIRRORING_DRIVER == 0
                && String::from_utf16_lossy(&dd.DeviceString).starts_with(super::MTT_IDD_DEVICE_STRING)
                && matches_driver(&dd)
            {
                let name = String::from_utf16_lossy(&dd.DeviceName).trim_end_matches('\0').to_owned();
                list.push((name, dd.StateFlags & DISPLAY_DEVICE_ACTIVE != 0));
            }
        }
        list
    }

    fn has_other_screen(name: &str) -> bool {
        windows::get_device_names(None).iter().any(|n| !windows::is_device_name(n, name))
    }

    fn switch(name: &str, enable: bool) -> ResultType<()> {
        if !outputs().iter().any(|(n, active)| n == name && *active != enable) {
            bail!("Virtual output changed during setup.");
        }
        let mut dm: DEVMODEW = unsafe { std::mem::zeroed() };
        dm.dmSize = std::mem::size_of::<DEVMODEW>() as _;
        dm.dmFields = DM_POSITION | DM_PELSWIDTH | DM_PELSHEIGHT;
        if enable {
            dm.dmPelsWidth = 1920;
            dm.dmPelsHeight = 1080;
            if has_other_screen(name) {
                let mut right = 0;
                for display in windows::get_device_names(None) {
                    let wide: Vec<_> = display.encode_utf16().collect();
                    let mut current: DEVMODEW = unsafe { std::mem::zeroed() };
                    current.dmSize = std::mem::size_of::<DEVMODEW>() as _;
                    use winapi::um::winuser::{EnumDisplaySettingsW, ENUM_CURRENT_SETTINGS};
                    if unsafe { EnumDisplaySettingsW(wide.as_ptr(), ENUM_CURRENT_SETTINGS, &mut current) } != 0 {
                        right = right.max(unsafe { current.u1.s2().dmPosition.x } + current.dmPelsWidth as i32);
                    }
                }
                unsafe { dm.u1.s2_mut().dmPosition.x = right };
            }
        } else if !has_other_screen(name) {
            bail!("Refusing to disconnect the last display.");
        }
        let wide: Vec<_> = name.encode_utf16().chain(Some(0)).collect();
        let result = unsafe {
            ChangeDisplaySettingsExW(
                wide.as_ptr(), &mut dm, std::ptr::null_mut(),
                CDS_UPDATEREGISTRY, std::ptr::null_mut(),
            )
        };
        if result != DISP_CHANGE_SUCCESSFUL {
            bail!("Virtual display mode change failed ({})", result);
        }
        Ok(())
    }

    pub fn plug_in_headless() -> ResultType<()> {
        if get_monitor_count() == 0 {
            plug_in_monitor()?;
        }
        Ok(())
    }

    pub fn plug_in_monitor() -> ResultType<()> {
        let mut owned = OWNED.lock().unwrap();
        let Some((name, _)) = outputs().into_iter().find(|(_, active)| !active) else {
            bail!("No idle Virtual Display Driver output. Check Setup-Virtual-Display.cmd.");
        };
        if owned.as_ref().is_some_and(|n| n != &name && is_my_display(n)) {
            bail!("Already using a virtual display.");
        }
        switch(&name, true)?;
        *owned = Some(name);
        Ok(())
    }

    pub fn reset_all() -> ResultType<()> {
        let mut owned = OWNED.lock().unwrap();
        if let Some(name) = owned.as_ref() {
            if is_my_display(name) {
                if !has_other_screen(name) {
                    return Ok(());
                }
                switch(name, false)?;
            }
            *owned = None;
        }
        Ok(())
    }

    pub fn get_monitor_count() -> usize {
        outputs().iter().filter(|(_, active)| *active).count()
    }

    pub fn owns_only_monitor(name: &str) -> bool {
        OWNED.lock().unwrap().as_deref() == Some(name)
            && windows::get_device_names(None).len() == 1
            && is_my_display(name)
    }

    pub fn is_my_display(name: &str) -> bool {
        outputs().iter().any(|(n, active)| *active && n == name)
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
