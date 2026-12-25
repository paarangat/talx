//! Pressing keys on X11, whatever the keyboard layout.
//!
//! Programs see key positions and look the letter up in the current layout. So the position of
//! "v" depends on the layout, and in some layouts there is none. Then a layout that has it is
//! switched on for a moment, or an unused key is lent the letter.

use super::X;
use crate::paste::{HOLD_MODIFIER, RELEASE_MODIFIERS};
use crate::system::chord::Chord;
use std::collections::HashMap;
use std::time::{Duration, Instant};
use x11rb::protocol::xkb::{ConnectionExt as _, Group, KeySymMap, MapPart, ID};
use x11rb::protocol::xproto::{
    ConnectionExt as _, Keycode, Keysym, ModMask, KEY_PRESS_EVENT, KEY_RELEASE_EVENT,
};
use x11rb::protocol::xtest::ConnectionExt as _;
use x11rb::wrapper::ConnectionExt as _;
use x11rb::NONE;

const SHIFT_L: Keysym = 0xffe1;
const CONTROL_L: Keysym = 0xffe3;
const TAB: Keysym = 0xff09;
const RETURN: Keysym = 0xff0d;

/// Between pressing and releasing, and between letters. Apps that draw while they read the
/// keyboard lose letters below this.
const TAP: Duration = Duration::from_millis(2);

/// Apps need to hear about a lent key before it is pressed, and to have looked it up before it is
/// taken back.
const LEND: Duration = Duration::from_millis(120);

/// How many letters are typed before looking again whether the user is still in the same window.
const LOOK_AGAIN: usize = 20;

#[derive(Debug, PartialEq)]
pub enum Typing {
    Done,
    /// This keyboard cannot type the text. Nothing was written.
    Impossible,
    /// Stopped in the middle.
    Interrupted,
}

pub struct Keyboard<'a> {
    x: &'a X,
    keys: Keys,
    /// Keys that currently have a letter from us.
    lent: Vec<Keycode>,
}

impl<'a> Keyboard<'a> {
    pub fn open(x: &'a X) -> Option<Self> {
        match Self::try_open(x) {
            Ok(keyboard) => Some(keyboard),
            Err(error) => {
                log::warn!("the X server does not let us press keys: {error}");
                None
            }
        }
    }

    fn try_open(x: &'a X) -> anyhow::Result<Self> {
        x.conn.xtest_get_version(2, 2)?.reply()?;
        anyhow::ensure!(x.conn.xkb_use_extension(1, 0)?.reply()?.supported, "no keyboard extension");
        Ok(Self { x, keys: Keys::read(x)?, lent: Vec::new() })
    }

    /// Waits for the user to let go of Ctrl, Alt, Shift and Super, then lets go of them itself.
    /// Together with ours they would make a different shortcut.
    pub fn release_modifiers(&self) {
        let deadline = Instant::now() + RELEASE_MODIFIERS;
        loop {
            let held = self.held_modifiers().unwrap_or_default();
            if held.is_empty() {
                return;
            }
            if Instant::now() >= deadline {
                for key in held {
                    let _ = self.event(KEY_RELEASE_EVENT, key);
                }
                let _ = self.x.conn.sync();
                return;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    fn held_modifiers(&self) -> anyhow::Result<Vec<Keycode>> {
        let down = self.x.conn.query_keymap()?.reply()?.keys;
        let modifiers = self.x.conn.get_modifier_mapping()?.reply()?;
        let per_modifier = usize::from(modifiers.keycodes_per_modifier());
        let mut held = Vec::new();
        for (modifier, keys) in modifiers.keycodes.chunks(per_modifier.max(1)).enumerate() {
            // The second one is Caps Lock, which is about being on and not about being held.
            let keys = keys.iter().filter(|key| **key != 0 && modifier != 1);
            held.extend(keys.filter(|key| down[usize::from(**key / 8)] & (1 << (**key % 8)) != 0));
        }
        Ok(held)
    }

    pub fn press(&mut self, chord: Chord) -> bool {
        self.try_press(chord).inspect_err(|error| log::warn!("could not press keys: {error}")).is_ok()
    }

    fn try_press(&mut self, chord: Chord) -> anyhow::Result<()> {
        let current = u8::from(self.x.conn.xkb_get_state(ID::USE_CORE_KBD.into())?.reply()?.group);
        let keysym = chord.key.keysym();
        let (key, group) = match self.keys.unshifted(keysym, current) {
            Some(found) => found,
            None => {
                let lent = self.lend(&[keysym])?;
                (*lent.get(&keysym).ok_or_else(|| anyhow::anyhow!("no free key"))?, current)
            }
        };
        let modifier = |keysym| {
            self.keys
                .unshifted(keysym, current)
                .map(|(key, _)| key)
                .ok_or_else(|| anyhow::anyhow!("no modifier key"))
        };
        let mut modifiers = Vec::new();
        if chord.ctrl {
            modifiers.push(modifier(CONTROL_L)?);
        }
        if chord.shift {
            modifiers.push(modifier(SHIFT_L)?);
        }
        self.in_layout(group, || {
            for modifier in &modifiers {
                self.event(KEY_PRESS_EVENT, *modifier)?;
            }
            self.event(KEY_PRESS_EVENT, key)?;
            self.x.conn.sync()?;
            std::thread::sleep(TAP);
            self.event(KEY_RELEASE_EVENT, key)?;
            self.x.conn.sync()?;
            std::thread::sleep(if modifiers.is_empty() { TAP } else { HOLD_MODIFIER });
            for modifier in modifiers.iter().rev() {
                self.event(KEY_RELEASE_EVENT, *modifier)?;
            }
            Ok(())
        })
    }

    /// Types `text` letter by letter for as long as `still_there` says so.
    pub fn type_text(&mut self, text: &str, still_there: impl Fn() -> bool) -> Typing {
        let mut written = 0;
        match self.try_type(text, &still_there, &mut written) {
            Ok(true) => Typing::Done,
            result => {
                if let Err(error) = result {
                    log::warn!("could not type: {error}");
                }
                if written == 0 {
                    Typing::Impossible
                } else {
                    Typing::Interrupted
                }
            }
        }
    }

    fn try_type(
        &mut self,
        text: &str,
        still_there: &impl Fn() -> bool,
        written: &mut usize,
    ) -> anyhow::Result<bool> {
        let group = u8::from(self.x.conn.xkb_get_state(ID::USE_CORE_KBD.into())?.reply()?.group);
        let known = self.keys.letters(group);
        let shift = self.keys.unshifted(SHIFT_L, group).map(|(key, _)| key);
        let letters: Vec<Keysym> = text.chars().filter(|c| *c != '\r').map(keysym).collect();
        let mut rest = &letters[..];
        while !rest.is_empty() {
            let (count, missing) = batch(rest, &known, self.keys.spare.len());
            anyhow::ensure!(count > 0, "no free keys");
            let lent = if missing.is_empty() { HashMap::new() } else { self.lend(&missing)? };
            let (now, later) = rest.split_at(count);
            let finished = self.in_layout(group, || {
                for some in now.chunks(LOOK_AGAIN) {
                    if !still_there() {
                        return Ok(false);
                    }
                    for letter in some {
                        match known.get(letter) {
                            Some((key, true)) => self.tap(*key, shift)?,
                            Some((key, false)) => self.tap(*key, None)?,
                            None => self.tap(lent[letter], None)?,
                        }
                        *written += 1;
                    }
                }
                Ok(true)
            })?;
            if !finished {
                return Ok(false);
            }
            rest = later;
        }
        Ok(true)
    }

    fn tap(&self, key: Keycode, shift: Option<Keycode>) -> anyhow::Result<()> {
        if let Some(shift) = shift {
            self.event(KEY_PRESS_EVENT, shift)?;
        }
        self.event(KEY_PRESS_EVENT, key)?;
        self.event(KEY_RELEASE_EVENT, key)?;
        if let Some(shift) = shift {
            self.event(KEY_RELEASE_EVENT, shift)?;
        }
        self.x.conn.sync()?;
        std::thread::sleep(TAP);
        Ok(())
    }

    fn event(&self, kind: u8, key: Keycode) -> anyhow::Result<()> {
        self.x.conn.xtest_fake_input(kind, key, 0, NONE, 0, 0, 0)?;
        Ok(())
    }

    /// Runs `press` with the given layout switched on and Caps Lock off, then puts both back.
    fn in_layout<T>(&self, group: u8, press: impl FnOnce() -> anyhow::Result<T>) -> anyhow::Result<T> {
        let state = self.x.conn.xkb_get_state(ID::USE_CORE_KBD.into())?.reply()?;
        let caps = state.locked_mods & ModMask::LOCK;
        let changed = u16::from(caps) != 0 || u8::from(state.group) != group;
        if changed {
            self.set_locks(ModMask::from(0u16), Group::from(group))?;
        }
        let result = press();
        if changed {
            self.set_locks(caps, state.locked_group)?;
        }
        self.x.conn.sync()?;
        result
    }

    fn set_locks(&self, caps: ModMask, group: Group) -> anyhow::Result<()> {
        let nothing = ModMask::from(0u16);
        let keyboard = ID::USE_CORE_KBD.into();
        self.x.conn.xkb_latch_lock_state(keyboard, ModMask::LOCK, caps, true, group, nothing, false, 0)?;
        self.x.conn.sync()?;
        Ok(())
    }

    /// Gives the letters to unused keys, instead of those lent before.
    fn lend(&mut self, letters: &[Keysym]) -> anyhow::Result<HashMap<Keysym, Keycode>> {
        self.take_back()?;
        let lent: Vec<(Keycode, Keysym)> =
            self.keys.spare.iter().copied().zip(letters.iter().copied()).collect();
        self.lent = lent.iter().map(|(key, _)| *key).collect();
        self.map(&lent)?;
        std::thread::sleep(LEND);
        Ok(lent.into_iter().map(|(key, letter)| (letter, key)).collect())
    }

    fn take_back(&mut self) -> anyhow::Result<()> {
        if self.lent.is_empty() {
            return Ok(());
        }
        std::thread::sleep(LEND);
        let empty: Vec<(Keycode, Keysym)> = self.lent.drain(..).map(|key| (key, NONE)).collect();
        self.map(&empty)
    }

    fn map(&self, keys: &[(Keycode, Keysym)]) -> anyhow::Result<()> {
        // Every request makes all programs read the keyboard again, so neighbours go together.
        for run in keys.chunk_by(|a, b| a.0 + 1 == b.0) {
            // The same letter with and without Shift, or the server makes up a capital.
            let letters: Vec<Keysym> = run.iter().flat_map(|(_, letter)| [*letter, *letter]).collect();
            self.x.conn.change_keyboard_mapping(run.len() as u8, run[0].0, 2, &letters)?;
        }
        self.x.conn.sync()?;
        Ok(())
    }
}

impl Drop for Keyboard<'_> {
    fn drop(&mut self) {
        if self.take_back().is_err() {
            log::warn!("could not take back the keys we borrowed");
        }
    }
}

/// How many of `letters` can be typed in one go, and which of them need a free key for it.
fn batch(letters: &[Keysym], known: &HashMap<Keysym, (Keycode, bool)>, spare: usize) -> (usize, Vec<Keysym>) {
    let mut missing: Vec<Keysym> = Vec::new();
    for (count, letter) in letters.iter().enumerate() {
        if known.contains_key(letter) || missing.contains(letter) {
            continue;
        }
        if missing.len() == spare {
            return (count, missing);
        }
        missing.push(*letter);
    }
    (letters.len(), missing)
}

/// X11 has its own numbers for letters: Latin ones are the same as in Unicode, control keys are
/// special, and everything else is Unicode with a mark on top.
fn keysym(c: char) -> Keysym {
    match c {
        '\n' => RETURN,
        '\t' => TAB,
        ' '..='~' | '\u{a0}'..='\u{ff}' => c.into(),
        _ => 0x0100_0000 | u32::from(c),
    }
}

/// What is printed on the keys, in up to four layouts the user can switch between.
pub struct Keys {
    first: Keycode,
    keys: Vec<KeySymMap>,
    spare: Vec<Keycode>,
}

impl Keys {
    /// Needs `xkb_use_extension` on the connection before.
    pub fn read(x: &X) -> anyhow::Result<Self> {
        let keyboard = ID::USE_CORE_KBD.into();
        let none = MapPart::from(0u8);
        let no_mods = 0u16.into();
        let map = x
            .conn
            .xkb_get_map(
                keyboard,
                MapPart::KEY_SYMS,
                none,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                0,
                no_mods,
                0,
                0,
                0,
                0,
                0,
                0,
            )?
            .reply()?;
        let modifiers = x.conn.get_modifier_mapping()?.reply()?.keycodes;
        Ok(Self::new(map.first_key_sym, map.map.syms_rtrn.unwrap_or_default(), &modifiers))
    }

    fn new(first: Keycode, keys: Vec<KeySymMap>, modifiers: &[Keycode]) -> Self {
        let mut all = Self { first, keys, spare: Vec::new() };
        // Some programs take the very first key code for "no key".
        let empty = all.iter().filter(|(code, key)| *code > 8 && key.syms.iter().all(|sym| *sym == NONE));
        all.spare = empty.map(|(code, _)| code).filter(|code| !modifiers.contains(code)).collect();
        all
    }

    fn iter(&self) -> impl Iterator<Item = (Keycode, &KeySymMap)> {
        (self.first..=Keycode::MAX).zip(&self.keys)
    }

    /// The letter on a key in one layout, without Shift (0) or with it (1).
    fn letter(key: &KeySymMap, group: u8, level: usize) -> Option<Keysym> {
        // A key with fewer layouts than the keyboard starts again with its first.
        let group = usize::from(group.checked_rem(key.group_info & 0x0f)?);
        let width = usize::from(key.width);
        (level < width)
            .then(|| key.syms.get(group * width + level).copied())
            .flatten()
            .filter(|sym| *sym != NONE)
    }

    /// The key that gives `keysym` by itself, in the current layout if possible, and the layout.
    fn unshifted(&self, keysym: Keysym, current: u8) -> Option<(Keycode, u8)> {
        [current, 0, 1, 2, 3].into_iter().find_map(|group| {
            let found = self.iter().find(|(_, key)| Self::letter(key, group, 0) == Some(keysym));
            found.map(|(code, _)| (code, group))
        })
    }

    /// Everything the layout can type, and whether it needs Shift.
    fn letters(&self, group: u8) -> HashMap<Keysym, (Keycode, bool)> {
        let mut letters = HashMap::new();
        for level in [0, 1] {
            for (code, key) in self.iter() {
                if let Some(letter) = Self::letter(key, group, level) {
                    letters.entry(letter).or_insert((code, level == 1));
                }
            }
        }
        letters
    }

    /// All keys that give one of `keysyms` by themselves, in any layout.
    pub fn with_any(&self, keysyms: &[Keysym]) -> Vec<Keycode> {
        let has =
            |key| (0..4).any(|group| Self::letter(key, group, 0).is_some_and(|sym| keysyms.contains(&sym)));
        self.iter().filter(|(_, key)| has(key)).map(|(code, _)| code).collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn key(groups: u8, width: u8, syms: &[Keysym]) -> KeySymMap {
        KeySymMap { kt_index: [0; 4], group_info: groups, width, syms: syms.to_vec() }
    }

    /// "us" and "ru" on two keys, Return on one, and three without a letter, one a modifier.
    fn us_and_ru() -> Keys {
        let v = key(2, 2, &[0x76, 0x56, 0x6cd, 0x6ed]);
        let a = key(2, 2, &[0x61, 0x41, 0x6c6, 0x6e6]);
        let enter = key(1, 1, &[RETURN]);
        let nothing = || key(0, 0, &[]);
        Keys::new(8, vec![nothing(), v, a, enter, nothing(), nothing(), nothing()], &[13, 0])
    }

    #[test]
    fn a_letter_is_found_in_the_other_layout() {
        let keys = us_and_ru();
        assert_eq!(keys.unshifted(0x76, 0), Some((9, 0)));
        assert_eq!(keys.unshifted(0x76, 1), Some((9, 0)));
        // Only one layout on this key: it counts for both.
        assert_eq!(keys.unshifted(RETURN, 1), Some((11, 1)));
        assert_eq!(keys.unshifted(0x7a, 0), None);
    }

    #[test]
    fn letters_come_with_and_without_shift() {
        let letters = us_and_ru().letters(0);
        assert_eq!(letters.get(&0x61), Some(&(10, false)));
        assert_eq!(letters.get(&0x41), Some(&(10, true)));
        assert_eq!(letters.get(&0x6c6), None);
    }

    #[test]
    fn modifiers_and_the_first_key_are_not_lent() {
        assert_eq!(us_and_ru().spare, [12, 14]);
    }

    #[test]
    fn a_batch_ends_when_the_free_keys_are_used_up() {
        let known = us_and_ru().letters(0);
        let text: Vec<Keysym> = "aбббaвг".chars().map(keysym).collect();
        let (count, missing) = batch(&text, &known, 2);
        assert_eq!((count, missing.len()), (6, 2));
        assert_eq!(batch(&text, &known, 0).0, 1);
    }

    #[test]
    fn letters_have_their_x11_numbers() {
        assert_eq!([keysym('A'), keysym('é'), keysym('\n')], [0x41, 0xe9, RETURN]);
        assert_eq!([keysym('न'), keysym('🚀')], [0x0100_0928, 0x0101_f680]);
    }
}
