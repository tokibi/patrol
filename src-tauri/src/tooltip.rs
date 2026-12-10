//! ツールチップが出るまでの待ち時間。WebViewの `title` は AppKit のツールチップとして出るので、
//! 待ち時間は Web 側では変えられず、AppKit が UserDefaults の `NSInitialToolTipDelay`(ミリ秒)から読む。
//! 既定の待ち時間ではアイコンの説明が出るのが遅いため、起動時に短い値を登録する。
//! 登録はメモリ上の既定値(registration domain)だけで、UserDefaults のファイルには書かない

/// アイコンにホバーしてからツールチップが出るまで(ms)
pub const INITIAL_DELAY_MS: i32 = 400;

#[cfg(target_os = "macos")]
const KEY: &str = "NSInitialToolTipDelay";

/// AppKit がツールチップを初めて出す前に呼ぶ
#[cfg(target_os = "macos")]
pub fn shorten_initial_delay() {
    use objc2::rc::Retained;
    use objc2::runtime::AnyObject;
    use objc2_foundation::{NSDictionary, NSNumber, NSString, NSUserDefaults};

    let key = NSString::from_str(KEY);
    let value = NSNumber::new_i32(INITIAL_DELAY_MS);
    let defaults = NSDictionary::from_slices(&[&*key], &[&*value]);
    // SAFETY: NSDictionaryの値の型は注釈だけで、実体は同じ。registerDefaultsは値にplistの型を求め、
    // 値はNSNumberだけ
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
