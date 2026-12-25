//! The keyboard shortcuts Talx presses for the user, and how each program that can press keys
//! wants to hear about them.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Key {
    C,
    V,
    Z,
    Insert,
    Return,
    BackSpace,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub ctrl: bool,
    pub shift: bool,
    pub key: Key,
}

impl Chord {
    pub const COPY: Self = Self { ctrl: true, shift: false, key: Key::C };
    pub const PASTE: Self = Self { ctrl: true, shift: false, key: Key::V };
    /// In a terminal Ctrl+V means something else.
    pub const PASTE_IN_TERMINAL: Self = Self { ctrl: true, shift: true, key: Key::V };
    /// Pastes in apps and in terminals, on every keyboard layout. Terminals take the selected
    /// text for this instead of the clipboard, so the text has to be offered as both.
    pub const SHIFT_INSERT: Self = Self { ctrl: false, shift: true, key: Key::Insert };
    pub const UNDO: Self = Self { ctrl: true, shift: false, key: Key::Z };
    pub const ENTER: Self = Self { ctrl: false, shift: false, key: Key::Return };
    pub const BACKSPACE: Self = Self { ctrl: false, shift: false, key: Key::BackSpace };

    /// `wtype -M ctrl -k v -m ctrl`
    pub fn for_wtype(self) -> Vec<&'static str> {
        let mut args = Vec::new();
        for modifier in self.modifiers() {
            args.extend(["-M", modifier]);
        }
        args.extend(["-k", self.key.keysym_name()]);
        for modifier in self.modifiers() {
            args.extend(["-m", modifier]);
        }
        args
    }

    /// `ctrl+v`, as `dotool` and old versions of `ydotool` spell it.
    pub fn with_plus(self) -> String {
        let key = match self.key {
            Key::C => "c",
            Key::V => "v",
            Key::Z => "z",
            Key::Insert => "insert",
            Key::Return => "enter",
            Key::BackSpace => "backspace",
        };
        self.modifiers().chain([key]).collect::<Vec<_>>().join("+")
    }

    /// `29:1 47:1 47:0 29:0`: key numbers of the Linux kernel, pressed and released, as `ydotool`
    /// spells it since version 1.
    pub fn as_key_codes(self) -> Vec<String> {
        let key = match self.key {
            Key::C => 46,
            Key::V => 47,
            Key::Z => 44,
            Key::Insert => 110,
            Key::Return => 28,
            Key::BackSpace => 14,
        };
        let codes = self.modifiers().map(|m| if m == "ctrl" { 29 } else { 42 }).chain([key]);
        let down: Vec<i32> = codes.collect();
        let up = down.iter().rev().map(|code| format!("{code}:0"));
        down.iter().map(|code| format!("{code}:1")).chain(up).collect()
    }

    fn modifiers(self) -> impl Iterator<Item = &'static str> {
        [self.ctrl.then_some("ctrl"), self.shift.then_some("shift")].into_iter().flatten()
    }
}

impl Key {
    fn keysym_name(self) -> &'static str {
        match self {
            Key::C => "c",
            Key::V => "v",
            Key::Z => "z",
            Key::Insert => "Insert",
            Key::Return => "Return",
            Key::BackSpace => "BackSpace",
        }
    }

    pub fn keysym(self) -> u32 {
        match self {
            Key::C => 0x63,
            Key::V => 0x76,
            Key::Z => 0x7a,
            Key::Insert => 0xff63,
            Key::Return => 0xff0d,
            Key::BackSpace => 0xff08,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn each_program_gets_its_own_spelling() {
        let terminal = Chord::PASTE_IN_TERMINAL;
        assert_eq!(terminal.for_wtype().join(" "), "-M ctrl -M shift -k v -m ctrl -m shift");
        assert_eq!(terminal.with_plus(), "ctrl+shift+v");
        // Modifiers go down first and come up last, or the app sees a plain V.
        assert_eq!(terminal.as_key_codes().join(" "), "29:1 42:1 47:1 47:0 42:0 29:0");
        assert_eq!(Chord::SHIFT_INSERT.as_key_codes().join(" "), "42:1 110:1 110:0 42:0");
        assert_eq!(Chord::ENTER.for_wtype(), ["-k", "Return"]);
    }
}
