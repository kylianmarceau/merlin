//! The shell's preferences in user defaults, as `MerlinShell.<key>`: the
//! React shell's keys, shared by every profile like the window layout
//! AppKit remembers. Defaults are never written; a missing key reads as
//! its default.

use objc2::rc::Retained;
use objc2::runtime::AnyObject;
use objc2_foundation::{NSString, NSUserDefaults};

/// Where every shell preference's key starts.
pub const PREFIX: &str = "MerlinShell.";

fn key(name: &str) -> Retained<NSString> {
    NSString::from_str(&format!("{PREFIX}{name}"))
}

/// The string stored for the shell preference `name`.
pub fn read(name: &str) -> Option<String> {
    NSUserDefaults::standardUserDefaults()
        .stringForKey(&key(name))
        .map(|value| value.to_string())
}

/// Stores `value` for the shell preference `name`, or removes it for `None`.
pub fn write(name: &str, value: Option<&str>) {
    let defaults = NSUserDefaults::standardUserDefaults();
    match value {
        Some(value) => {
            let value = NSString::from_str(value);
            let object: &AnyObject = &value;
            // SAFETY: An NSString is a property-list object, which is what
            // user defaults store; both arguments are live.
            unsafe { defaults.setObject_forKey(Some(object), &key(name)) };
        }
        None => defaults.removeObjectForKey(&key(name)),
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn writes_reads_and_removes() {
        let name = format!("test.{}", std::process::id());
        super::write(&name, Some("popup"));
        assert_eq!(super::read(&name).as_deref(), Some("popup"));
        super::write(&name, None);
        assert_eq!(super::read(&name), None);
    }
}
