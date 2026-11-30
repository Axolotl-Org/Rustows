//! Per-user shortcuts shared by the taskbar and the standalone search card.
use std::{io, path::PathBuf};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Action {
    Search,
    Switch,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Chord {
    pub mods: u32,
    pub key: u32,
}

impl Chord {
    pub fn label(self) -> String {
        let key = match self.key {
            9 => "Tab".into(),
            32 => "Space".into(),
            0x70..=0x7b => format!("F{}", self.key - 0x6f),
            k => char::from_u32(k).unwrap_or('?').to_string(),
        };
        let mut label = String::new();
        for (bit, name) in [(2, "Ctrl+"), (1, "Alt+"), (4, "Shift+")] {
            if self.mods & bit != 0 {
                label.push_str(name);
            }
        }
        label + &key
    }
}

impl Action {
    pub fn default_chord(self) -> Chord {
        Chord {
            mods: 1,
            key: if self == Self::Search { 32 } else { 9 },
        }
    }

    pub fn allows(self, c: Chord) -> bool {
        if self == Self::Switch && c.mods & 4 != 0 {
            return false;
        }
        matches!(c.mods, 1 | 2 | 3 | 5 | 6 | 7)
            && matches!(c.key, 9 | 32 | 0x30..=0x39 | 0x41..=0x5a | 0x70..=0x7a)
            && !(c.mods == 1 && c.key == 0x73) // Alt+F4
            && !(c.mods == 3 && c.key == b'T' as u32) // tile windows
    }

    fn path(self) -> io::Result<PathBuf> {
        let dir = std::env::var_os("APPDATA").ok_or_else(|| io::Error::other("APPDATA unavailable"))?;
        Ok(PathBuf::from(dir).join("WinRust").join(match self {
            Self::Search => "search-shortcut.txt",
            Self::Switch => "switch-shortcut.txt",
        }))
    }

    pub fn read(self) -> Chord {
        self.path()
            .ok()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|s| crate::mods::combo(&s))
            .map(|(mods, key)| Chord { mods, key })
            .filter(|&c| self.allows(c))
            .unwrap_or_else(|| self.default_chord())
    }

    pub fn save(self, chord: Chord) -> io::Result<()> {
        let path = self.path()?;
        std::fs::create_dir_all(path.parent().unwrap())?;
        std::fs::write(path, chord.label())
    }
}

pub fn overlap(search: Chord, switcher: Chord) -> bool {
    search.key == switcher.key && search.mods & !4 == switcher.mods
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reverse_switching_reserves_shift() {
        let switcher = Action::Switch.default_chord();
        assert!(overlap(Chord { mods: 5, key: 9 }, switcher));
        assert!(!overlap(Action::Search.default_chord(), switcher));
    }

    #[test]
    fn bindings_round_trip_and_keep_a_modifier() {
        for key in 0..256 {
            for mods in 0..16 {
                let c = Chord { mods, key };
                if Action::Search.allows(c) {
                    assert_eq!(crate::mods::combo(&c.label()), Some((mods, key)));
                    assert_ne!(mods & 3, 0);
                }
            }
        }
    }
}
