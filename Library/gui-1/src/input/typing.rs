// Typed text, made from keys with a fixed table of a US keyboard, so that a key
// types the same on any computer.

use crate::input::devices::Key;

// Each key, what it types, and what it types with Shift.
const PUNCTUATION: [(u8, char, char); 11] = [
    (0xBA, ';', ':'),
    (0xBB, '=', '+'),
    (0xBC, ',', '<'),
    (0xBD, '-', '_'),
    (0xBE, '.', '>'),
    (0xBF, '/', '?'),
    (0xC0, '`', '~'),
    (0xDB, '[', '{'),
    (0xDC, '\\', '|'),
    (0xDD, ']', '}'),
    (0xDE, '\'', '"'),
];

const SHIFTED_DIGITS: [char; 10] = [')', '!', '@', '#', '$', '%', '^', '&', '*', '('];

const NUMPAD: [(u8, char); 5] = [(0x6A, '*'), (0x6B, '+'), (0x6D, '-'), (0x6E, '.'), (0x6F, '/')];

pub fn typed(key: Key, shift: bool) -> Option<char> {
    let code = key.0;
    match code {
        b'A'..=b'Z' => Some(if shift { code as char } else { code.to_ascii_lowercase() as char }),
        b'0'..=b'9' => Some(if shift { SHIFTED_DIGITS[(code - b'0') as usize] } else { code as char }),
        0x20 => Some(' '),
        0x60..=0x69 => Some((b'0' + code - 0x60) as char),
        _ => PUNCTUATION
            .iter()
            .find(|(punctuation, _, _)| *punctuation == code)
            .map(|(_, plain, shifted)| if shift { *shifted } else { *plain })
            .or_else(|| NUMPAD.iter().find(|(numpad, _)| *numpad == code).map(|(_, character)| *character)),
    }
}

// The key that types the character, and whether it needs Shift. The main keys,
// and not the numpad's.
pub fn key_for(character: char) -> Option<(Key, bool)> {
    let main = (0x20..=0xDE).map(Key).filter(|key| !(0x60..=0x6F).contains(&key.0));
    for key in main {
        for shift in [false, true] {
            if typed(key, shift) == Some(character) {
                return Some((key, shift));
            }
        }
    }
    None
}
