// The driver must already be provisioned on a portable host. Only the login
// path may request a screen, never background display polling.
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
