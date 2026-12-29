//! Valeur éphémère pour la seule boîte de réinitialisation Windows.
use ring::rand::{SecureRandom, SystemRandom};
use zeroize::Zeroizing;

const LETTERS_DIGITS: &[u8] = b"abcdefghijkmnopqrstuvwxyzABCDEFGHJKLMNPQRSTUVWXYZ23456789";
const SYMBOLS: &[u8] = b"!#$%*+-=?@_";

pub(in crate::directory) fn generate(length: usize, symbols: bool) -> Option<Zeroizing<Vec<u16>>> {
    if !(16..=64).contains(&length) {
        return None;
    }
    let source = SystemRandom::new();
    let alphabet = LETTERS_DIGITS.len() + if symbols { SYMBOLS.len() } else { 0 };
    let cutoff = 256 - 256 % alphabet;
    let mut random = Zeroizing::new([0u8; 128]);
    // Rejeter les octets qui introduiraient un biais puis toute proposition
    // incomplète. Les classes requises n’occupent aucune position imposée.
    for _ in 0..128 {
        source.fill(random.as_mut_slice()).ok()?;
        let mut output = Zeroizing::new(Vec::with_capacity(length + 1));
        let mut classes = 0u8;
        for &byte in random.iter() {
            if usize::from(byte) >= cutoff {
                continue;
            }
            let index = usize::from(byte) % alphabet;
            let c = if index < LETTERS_DIGITS.len() {
                LETTERS_DIGITS[index]
            } else {
                SYMBOLS[index - LETTERS_DIGITS.len()]
            };
            classes |= match c {
                b'a'..=b'z' => 1,
                b'A'..=b'Z' => 2,
                b'2'..=b'9' => 4,
                _ => 8,
            };
            output.push(u16::from(c));
            if output.len() == length {
                if classes == if symbols { 15 } else { 7 } {
                    output.push(0);
                    return Some(output);
                }
                break;
            }
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn rejects_invalid_lengths_and_returns_only_requested_classes() {
        for length in [0, 15, 65, usize::MAX] {
            assert!(generate(length, true).is_none());
        }
        for length in [16, 24, 64] {
            for symbols in [true, false] {
                let output = generate(length, symbols).unwrap();
                assert_eq!(output.len(), length + 1);
                assert!(output[length] == 0);
                let body = &output[..length];
                assert!(body.iter().all(|&x| x < 128
                    && (LETTERS_DIGITS.contains(&(x as u8))
                        || (symbols && SYMBOLS.contains(&(x as u8))))));
                assert!(body.iter().any(|&x| (x as u8).is_ascii_lowercase()));
                assert!(body.iter().any(|&x| (x as u8).is_ascii_uppercase()));
                assert!(body.iter().any(|&x| (x as u8).is_ascii_digit()));
                assert_eq!(body.iter().any(|&x| SYMBOLS.contains(&(x as u8))), symbols);
            }
        }
    }
}
