// Driver setup belongs to local app startup. Only an authenticated login
// may request a screen, never background display polling.
#[derive(Debug, PartialEq)]
pub enum Provision {
    Skip,
    Install,
    RequestApproval,
}

pub fn provision(local_launch: bool, ready: bool, attempted: bool, elevated: bool) -> Provision {
    if !local_launch || ready || attempted {
        Provision::Skip
    } else if elevated {
        Provision::Install
    } else {
        Provision::RequestApproval
    }
}

// EnumDisplayDevices can return either the hardware ID or the instance path.
pub fn is_mtt_adapter(id: &str) -> bool {
    let id = id.trim_end_matches('\0').to_ascii_lowercase();
    id == r"root\mttvdd" || id.starts_with(r"root\mttvdd\") || id == "mttvdd"
}

pub fn should_attach(
    login: bool,
    supported: bool,
    missing_screen: bool,
    existing_virtual: usize,
) -> bool {
    login && supported && missing_screen && existing_virtual == 0
}

pub fn allow_auto_resize(only_owned_virtual: bool, width: i32, height: i32) -> bool {
    only_owned_virtual && (1024..=2560).contains(&width) && (720..=1600).contains(&height)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_match_virtual_driver_hardware_ids() {
        assert!(is_mtt_adapter("ROOT\\MttVDD\0\0"));
        assert!(is_mtt_adapter(r"Root\MttVDD\0001"));
        assert!(!is_mtt_adapter(r"ROOT\MttVDDOther"));
        assert!(!is_mtt_adapter(r"PCI\VEN_1234"));
    }

    #[test]
    fn setup_only_on_first_local_launch() {
        assert_eq!(provision(true, false, false, false), Provision::RequestApproval);
        assert_eq!(provision(true, false, false, true), Provision::Install);
        for elevated in [false, true] {
            assert_eq!(provision(false, false, false, elevated), Provision::Skip);
            assert_eq!(provision(true, true, false, elevated), Provision::Skip);
            assert_eq!(provision(true, false, true, elevated), Provision::Skip);
        }
    }

    #[test]
    fn attach_only_for_headless_login() {
        assert!(should_attach(true, true, true, 0));
        assert!(!should_attach(false, true, true, 0));
        assert!(!should_attach(true, false, true, 0));
        assert!(!should_attach(true, true, false, 0));
        assert!(!should_attach(true, true, true, 1));
    }

    #[test]
    fn phone_resize_requires_owned_screen_and_bounded_mode() {
        assert!(allow_auto_resize(true, 1920, 1080));
        assert!(allow_auto_resize(true, 2304, 1080));
        assert!(!allow_auto_resize(false, 1920, 1080));
        assert!(!allow_auto_resize(true, -1, 1080));
        assert!(!allow_auto_resize(true, 3840, 2160));
    }
}
