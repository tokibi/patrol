//! The wait time before a tooltip appears. The WebView's `title` shows up as an AppKit tooltip,
//! so the web side cannot change the wait time, and AppKit reads it from `NSInitialToolTipDelay` in UserDefaults (milliseconds).
//! With the default wait time, the explanation of an icon appears late, so a short value is registered at startup.
//! The registration goes only into the in-memory defaults (the registration domain) and is not written to the UserDefaults file

/// From hovering over an icon until the tooltip appears (ms)
#[cfg(target_os = "macos")]
pub const INITIAL_DELAY_MS: i32 = 400;

#[cfg(target_os = "macos")]
const KEY: &str = "NSInitialToolTipDelay";

/// Called before AppKit shows a tooltip for the first time
#[cfg(target_os = "macos")]
pub fn shorten_initial_delay() {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSUserDefaults};

    let key = NSString::from_str(KEY);
    let value = NSNumber::new_i32(INITIAL_DELAY_MS);
    let defaults = NSDictionary::from_slices(&[&*key], &[&*value]);
    // SAFETY: the value type of NSDictionary is only an annotation, and the actual objects are the same. registerDefaults requires plist types for values,
    // and the values are only NSNumber
    unsafe {
        let defaults = Retained::cast_unchecked::<NSDictionary<NSString, AnyObject>>(defaults);
        NSUserDefaults::standardUserDefaults().registerDefaults(&defaults);
    }
}

#[cfg(not(target_os = "macos"))]
pub fn shorten_initial_delay() {}

#[cfg(all(test, target_os = "macos"))]
mod tests {
    use objc2_foundation::{NSString, NSUserDefaults};

    use super::*;

    #[test]
    fn the_shorter_delay_is_registered_in_the_user_defaults() {
        shorten_initial_delay();
        let delay = NSUserDefaults::standardUserDefaults().integerForKey(&NSString::from_str(KEY));
        assert_eq!(delay, isize::try_from(INITIAL_DELAY_MS).unwrap());
    }
}
