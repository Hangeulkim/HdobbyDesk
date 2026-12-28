// Only the local interactive launcher can initiate Windows Installer.
pub fn should_install(local: bool, ready: bool, attempted: bool) -> bool {
    local && !ready && !attempted
}

pub fn may_fit(active: bool, name: Option<&str>, guid: Option<&str>, owned: Option<&str>) -> bool {
    active && (name == Some("zerovdd-headless-standby") || (owned.is_some() && guid == owned))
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
    fn fit_only_standby_or_our_active_display() {
        assert!(may_fit(true, Some("zerovdd-headless-standby"), None, None));
        assert!(may_fit(true, None, Some("own"), Some("own")));
        assert!(!may_fit(true, None, None, None));
        assert!(!may_fit(false, None, Some("own"), Some("own")));
        assert!(!may_fit(true, Some("HdobbyDesk"), Some("other"), Some("own")));
    }

    #[test]
    fn setup_only_on_first_local_launch() {
        assert!(should_install(true, false, false));
        assert!(!should_install(false, false, false));
        assert!(!should_install(true, true, false));
        assert!(!should_install(true, false, true));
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
