// SPDX-License-Identifier: GPL-2.0-or-later
//! The language of the texts shown to the person: Italian or English.
//!
//! The choice is a preference (`language`: "it", "en", or empty for the system's language).
//! Texts written for the model (tool descriptions and results, the kit) are in English only;
//! what the person reads goes through `t!` and `tf!`.

use std::sync::atomic::{AtomicU8, Ordering};

const UNSET: u8 = 0;
const IT: u8 = 1;
const EN: u8 = 2;

/// The language in use.
static CURRENT: AtomicU8 = AtomicU8::new(UNSET);
/// The language the window around us runs in (Wireshark's), when it told us.
static HOST: AtomicU8 = AtomicU8::new(UNSET);

fn of_locale(name: &str) -> u8 {
    let n = name.trim().to_ascii_lowercase();
    if n.is_empty() || n == "c" || n == "posix" {
        UNSET
    } else if n == "it" || n.starts_with("it_") || n.starts_with("it-") {
        IT
    } else {
        EN
    }
}

/// The system's language: WOA_LANG, then the usual locale variables, then (macOS) the
/// language chosen in System Settings. English when nothing says otherwise.
fn system() -> u8 {
    // Tests were written on the Italian texts: they must not depend on the machine they run on.
    if cfg!(test) {
        return IT;
    }
    for var in ["WOA_LANG", "LC_ALL", "LC_MESSAGES", "LANG"] {
        if let Ok(v) = std::env::var(var) {
            let l = of_locale(&v);
            if l != UNSET {
                return l;
            }
        }
    }
    #[cfg(target_os = "macos")]
    if let Ok(out) = std::process::Command::new("defaults").args(["read", "-g", "AppleLocale"]).output() {
        let l = of_locale(&String::from_utf8_lossy(&out.stdout));
        if l != UNSET {
            return l;
        }
    }
    EN
}

/// Apply the preference: "it", "en", anything else means the system's language.
pub fn set(pref: &str) {
    let l = match pref.trim().to_ascii_lowercase().as_str() {
        "it" => IT,
        "en" => EN,
        _ => match HOST.load(Ordering::Relaxed) {
            UNSET => system(),
            h => h,
        },
    };
    CURRENT.store(l, Ordering::Relaxed);
}

/// The locale of the window around us (for example `it_IT` from Wireshark): it decides when
/// the preference is "system".
pub fn set_host_locale(name: &str, pref: &str) {
    HOST.store(of_locale(name), Ordering::Relaxed);
    set(pref);
}

fn current() -> u8 {
    match CURRENT.load(Ordering::Relaxed) {
        UNSET => {
            // A program that never chose asks the system.
            let l = system();
            CURRENT.store(l, Ordering::Relaxed);
            l
        }
        l => l,
    }
}

/// English is the language in use.
pub fn en() -> bool {
    current() == EN
}

/// "it" or "en".
pub fn code() -> &'static str {
    if en() { "en" } else { "it" }
}

/// One of two texts, by the language in use.
#[macro_export]
macro_rules! t {
    ($it:expr, $en:expr $(,)?) => {
        if $crate::lang::en() { $en } else { $it }
    };
}

/// `format!` with one template per language (the same arguments for both).
#[macro_export]
macro_rules! tf {
    ($it:literal, $en:literal $(, $($arg:tt)*)?) => {
        if $crate::lang::en() { format!($en $(, $($arg)*)?) } else { format!($it $(, $($arg)*)?) }
    };
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn locales_map_to_a_language() {
        assert_eq!(of_locale("it_IT.UTF-8"), IT);
        assert_eq!(of_locale("it"), IT);
        assert_eq!(of_locale("en_US"), EN);
        assert_eq!(of_locale("de_DE"), EN);
        assert_eq!(of_locale("C"), UNSET);
        assert_eq!(of_locale(""), UNSET);
    }
}
