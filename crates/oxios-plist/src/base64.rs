//! Bytes as text, RFC 4648, section 4.

const LETTERS: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `bytes` as text.
pub fn write(bytes: &[u8]) -> String {
    let mut text = String::new();
    for three in bytes.chunks(3) {
        let whole = three
            .iter()
            .fold(0u32, |whole, b| whole << 8 | u32::from(*b));
        let whole = whole << (8 * (3 - three.len()));
        for at in 0..4 {
            let six = (whole >> (18 - 6 * at) & 63) as usize;
            text.push(if at <= three.len() {
                char::from(LETTERS[six])
            } else {
                '='
            });
        }
    }
    text
}

/// The bytes of `text`, in which spaces and lines' ends count for nothing; nothing if it is no such text.
pub fn read(text: &str) -> Option<Vec<u8>> {
    let mut letters: Vec<u8> = text.bytes().filter(|b| !b.is_ascii_whitespace()).collect();
    if !letters.len().is_multiple_of(4) {
        return None;
    }
    let ends = letters
        .iter()
        .rev()
        .take(2)
        .take_while(|b| **b == b'=')
        .count();
    letters.truncate(letters.len() - ends);
    let mut bytes = Vec::new();
    for four in letters.chunks(4) {
        let mut whole = 0u32;
        for letter in four {
            let six = LETTERS.iter().position(|l| l == letter)?;
            whole = whole << 6 | six as u32;
        }
        whole <<= 6 * (4 - four.len());
        let [_, three @ ..] = whole.to_be_bytes();
        let (told, rest) = three.split_at(four.len() - 1);
        // What is left over says nothing: one text for the same bytes.
        if rest.iter().any(|b| *b != 0) {
            return None;
        }
        bytes.extend(told);
    }
    Some(bytes)
}
