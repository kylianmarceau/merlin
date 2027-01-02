//! A shortcut that works in every app: the keys, how they are saved and
//! written, and which are fit to be one.

/// The keys held with it, in the order macOS writes them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Held {
    pub control: bool,
    pub option: bool,
    pub shift: bool,
    pub command: bool,
}

impl Held {
    /// Whether each is held, with its name and the sign on its key.
    pub fn each(self) -> [(bool, &'static str, &'static str); 4] {
        [(self.control, "control", "⌃"), (self.option, "option", "⌥"), (self.shift, "shift", "⇧"), (self.command, "command", "⌘")]
    }

    fn count(self) -> usize {
        self.each().into_iter().filter(|(held, ..)| *held).count()
    }
}

/// A shortcut: a key by its place on the keyboard, which is what macOS
/// listens for, and what is printed on it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct HotKey {
    pub held: Held,
    pub code: u16,
    pub name: String,
}

/// F1 to F20, which nobody types with.
const FUNCTION_KEYS: [u16; 20] = [122, 120, 99, 118, 96, 97, 98, 100, 101, 109, 103, 111, 105, 107, 113, 106, 64, 79, 80, 90];

/// The keys that print nothing, as macOS writes them.
fn named(code: u16) -> Option<String> {
    if let Some(at) = FUNCTION_KEYS.iter().position(|key| *key == code) {
        return Some(format!("F{}", at + 1));
    }
    let name = match code {
        36 => "↩",
        48 => "⇥",
        49 => "Space",
        51 => "⌫",
        53 => "⎋",
        76 => "⌤",
        115 => "↖",
        116 => "⇞",
        117 => "⌦",
        119 => "↘",
        121 => "⇟",
        123 => "←",
        124 => "→",
        125 => "↓",
        126 => "↑",
        _ => return None,
    };
    Some(name.to_owned())
}

impl HotKey {
    /// The key at `code`, which types `typed` on its own.
    pub fn new(held: Held, code: u16, typed: &str) -> Self {
        let name = named(code).unwrap_or_else(|| typed.trim().to_uppercase());
        Self { held, code, name }
    }

    /// Whether it can be taken from every other app: two keys held with it,
    /// one of them Command or Control, or a function key.
    pub fn fits(&self) -> bool {
        FUNCTION_KEYS.contains(&self.code)
            || (!self.name.is_empty() && self.held.count() >= 2 && (self.held.command || self.held.control))
    }

    /// Each key, for key caps.
    pub fn caps(&self) -> Vec<String> {
        let held = self.held.each().into_iter().filter(|(held, ..)| *held).map(|(_, _, sign)| sign.to_owned());
        held.chain([self.name.clone()]).collect()
    }

    /// As macOS writes it: "⌥⌘N".
    pub fn written(&self) -> String {
        self.caps().concat()
    }

    /// As saved: "option+command+45+N".
    pub fn encode(&self) -> String {
        let held = self.held.each().into_iter().filter(|(held, ..)| *held).map(|(_, name, _)| name.to_owned());
        held.chain([self.code.to_string(), self.name.clone()]).collect::<Vec<_>>().join("+")
    }

    pub fn parse(text: &str) -> Option<Self> {
        let mut held = Held::default();
        let mut rest = text;
        loop {
            let (part, after) = rest.split_once('+')?;
            rest = after;
            match part {
                "control" => held.control = true,
                "option" => held.option = true,
                "shift" => held.shift = true,
                "command" => held.command = true,
                // The name is last, and may itself be "+".
                code => return Some(Self::new(held, code.parse().ok()?, after)).filter(Self::fits),
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const HELD: Held = Held { control: false, option: true, shift: false, command: true };

    #[test]
    fn it_is_saved_and_read_back() {
        for key in [
            HotKey::new(HELD, 45, "n"),
            HotKey::new(HELD, 49, " "),
            HotKey::new(HELD, 24, "+"),
            HotKey::new(Held::default(), 96, ""),
        ] {
            assert_eq!(HotKey::parse(&key.encode()), Some(key));
        }
        assert_eq!(HotKey::new(HELD, 45, "n").encode(), "option+command+45+N");
        for broken in ["", "N", "command+45", "command+45+N", "option+command+x+N", "option+command+45+"] {
            assert_eq!(HotKey::parse(broken), None, "{broken}");
        }
    }

    #[test]
    fn it_is_written_as_macos_writes_it() {
        assert_eq!(HotKey::new(HELD, 45, "n").written(), "⌥⌘N");
        let all = Held { control: true, option: true, shift: true, command: true };
        assert_eq!(HotKey::new(all, 49, " ").caps(), ["⌃", "⌥", "⇧", "⌘", "Space"]);
        assert_eq!(HotKey::new(Held::default(), 90, "").written(), "F20");
    }

    #[test]
    fn it_leaves_keys_other_apps_need() {
        let key = |control, option, shift, command| HotKey::new(Held { control, option, shift, command }, 45, "n");
        // Command-N alone, and what types a letter.
        assert!(!key(false, false, false, true).fits());
        assert!(!key(false, true, true, false).fits());
        assert!(!key(false, false, false, false).fits());
        assert!(key(false, false, true, true).fits());
        assert!(key(true, true, false, false).fits());
        assert!(HotKey::new(Held::default(), 96, "").fits());
    }
}
