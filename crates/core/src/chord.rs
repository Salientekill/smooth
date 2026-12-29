//! Keys pressed together, and how they are written: `Win+Shift+S`.

/// The numbers are those Windows gives to keys.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Chord {
    pub win: bool,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub key: u16,
}

/// Letters and digits stand for themselves, and F1 to F24 are counted.
const NAMES: [(&str, u16); 31] = [
    ("Backspace", 0x08),
    ("Tab", 0x09),
    ("Enter", 0x0D),
    ("Pause", 0x13),
    ("Esc", 0x1B),
    ("Space", 0x20),
    ("PageUp", 0x21),
    ("PageDown", 0x22),
    ("End", 0x23),
    ("Home", 0x24),
    ("Left", 0x25),
    ("Up", 0x26),
    ("Right", 0x27),
    ("Down", 0x28),
    ("PrintScreen", 0x2C),
    ("Insert", 0x2D),
    ("Delete", 0x2E),
    ("Menu", 0x5D),
    ("Mute", 0xAD),
    ("VolumeDown", 0xAE),
    ("VolumeUp", 0xAF),
    ("NextTrack", 0xB0),
    ("PreviousTrack", 0xB1),
    ("StopTrack", 0xB2),
    ("PlayPause", 0xB3),
    ("Multiply", 0x6A),
    ("Add", 0x6B),
    ("Subtract", 0x6D),
    ("Comma", 0xBC),
    ("Minus", 0xBD),
    ("Period", 0xBE),
];

/// Whether it only means something together with others.
pub fn modifier(key: u16) -> bool {
    matches!(key, 0x10..=0x12 | 0x5B | 0x5C | 0xA0..=0xA5)
}

impl std::fmt::Display for Chord {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        for (on, name) in [(self.win, "Win+"), (self.ctrl, "Ctrl+"), (self.alt, "Alt+"), (self.shift, "Shift+")] {
            if on {
                f.write_str(name)?;
            }
        }
        match self.key {
            k @ (0x30..=0x39 | 0x41..=0x5A) => write!(f, "{}", k as u8 as char),
            k @ 0x70..=0x87 => write!(f, "F{}", k - 0x6F),
            k => match NAMES.iter().find(|n| n.1 == k) {
                Some(n) => f.write_str(n.0),
                // It has another name on every keyboard.
                None => write!(f, "0x{k:X}"),
            },
        }
    }
}

impl std::str::FromStr for Chord {
    type Err = ();
    fn from_str(s: &str) -> Result<Chord, ()> {
        let mut c = Chord::default();
        for part in s.split('+').map(str::trim) {
            // Nothing comes after the key itself.
            if c.key != 0 {
                return Err(());
            }
            match part.to_ascii_lowercase().as_str() {
                "win" => c.win = true,
                "ctrl" => c.ctrl = true,
                "alt" => c.alt = true,
                "shift" => c.shift = true,
                _ => c.key = key(part).ok_or(())?,
            }
        }
        if c.key == 0 {
            Err(())
        } else {
            Ok(c)
        }
    }
}
fn key(name: &str) -> Option<u16> {
    if let [b] = name.as_bytes() {
        return b.is_ascii_alphanumeric().then(|| b.to_ascii_uppercase() as u16);
    }
    if let Some(n) = name.strip_prefix(['F', 'f']).and_then(|n| n.parse::<u16>().ok()) {
        return (1..=24).contains(&n).then_some(0x6F + n);
    }
    if let Some(n) = name.strip_prefix("0x") {
        return u16::from_str_radix(n, 16).ok().filter(|n| (1..0xFF).contains(n) && !modifier(*n));
    }
    NAMES.iter().find(|n| n.0.eq_ignore_ascii_case(name)).map(|n| n.1)
}

/// Listens until a whole chord has been pressed.
#[derive(Debug, Default)]
pub struct Recorder {
    held: Chord,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Heard {
    Chord(Chord),
    /// Esc on its own: never mind.
    Nothing,
}
impl Recorder {
    pub fn step(&mut self, key: u16, down: bool) -> Option<Heard> {
        let h = &mut self.held;
        match key {
            0x5B | 0x5C => h.win = down,
            0x11 | 0xA2 | 0xA3 => h.ctrl = down,
            0x12 | 0xA4 | 0xA5 => h.alt = down,
            0x10 | 0xA0 | 0xA1 => h.shift = down,
            // Print Screen is only heard of when it is let go, on some computers.
            _ if down || key == 0x2C => {
                let all = Chord { key, ..*h };
                return Some(if all == (Chord { key: 0x1B, ..Default::default() }) { Heard::Nothing } else { Heard::Chord(all) });
            }
            _ => {}
        }
        None
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn written_and_read_again() {
        for s in ["Win+D", "Win+Shift+S", "Ctrl+Shift+Esc", "Ctrl+Alt+F12", "Win+Period", "PrintScreen", "Win+Ctrl+Left", "Ctrl+0xDB", "Alt+Tab", "Win+1"] {
            assert_eq!(s.parse::<Chord>().map(|c| c.to_string()).as_deref(), Ok(s));
        }
        assert_eq!(" win + shift + s ".parse::<Chord>().unwrap().to_string(), "Win+Shift+S");
        for key in (1..0xFF).filter(|k| !modifier(*k)) {
            let c = Chord { ctrl: true, key, ..Default::default() };
            assert_eq!(c.to_string().parse(), Ok(c), "{key:#x}");
        }
        for bad in ["", "Win", "Win+", "D+Win", "Win+D+E", "Ctrl+F25", "Ctrl+ż", "0x10", "Ctrl+0xFFFF", "+"] {
            assert_eq!(bad.parse::<Chord>(), Err(()), "{bad}");
        }
    }
    #[test]
    fn hears_a_whole_chord() {
        let hear = |keys: &[(u16, bool)]| {
            let mut r = Recorder::default();
            keys.iter().find_map(|k| r.step(k.0, k.1))
        };
        let chord = |s: &str| Some(Heard::Chord(s.parse().unwrap()));
        assert_eq!(hear(&[(0x5B, true), (0x44, true)]), chord("Win+D"));
        assert_eq!(hear(&[(0x5B, true), (0xA0, true), (0x53, true)]), chord("Win+Shift+S"));
        // Let go of again before the key.
        assert_eq!(hear(&[(0xA2, true), (0xA2, false), (0x74, true)]), chord("F5"));
        assert_eq!(hear(&[(0x5B, true), (0x5B, false)]), None);
        assert_eq!(hear(&[(0x1B, true)]), Some(Heard::Nothing));
        assert_eq!(hear(&[(0xA2, true), (0xA0, true), (0x1B, true)]), chord("Ctrl+Shift+Esc"));
        assert_eq!(hear(&[(0x2C, false)]), chord("PrintScreen"));
    }
}
