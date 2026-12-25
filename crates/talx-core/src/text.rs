//! Splitting text into words, spaces and signs, the same way everywhere.

use unicode_segmentation::UnicodeSegmentation;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Word,
    Space,
    /// Punctuation, symbols, emoji.
    Sign,
}

pub fn kind_of(piece: &str) -> Kind {
    if piece.chars().any(char::is_alphanumeric) {
        Kind::Word
    } else if piece.chars().all(char::is_whitespace) {
        Kind::Space
    } else {
        Kind::Sign
    }
}

/// Unicode word boundaries: "don't", "3.14" and "example.com" stay whole; every Han character
/// stands alone. Joining the pieces gives the text back.
pub fn pieces(text: &str) -> impl Iterator<Item = (&str, Kind)> {
    text.split_word_bounds().map(|p| (p, kind_of(p)))
}

/// Lower case with straight apostrophes, for comparing words.
pub fn fold(word: &str) -> String {
    if word.bytes().all(|b| b.is_ascii()) {
        return word.to_ascii_lowercase();
    }
    word.chars()
        .flat_map(char::to_lowercase)
        .map(|c| if c == '\u{2019}' { '\'' } else { c })
        .collect()
}

pub fn words(text: &str) -> Vec<String> {
    pieces(text)
        .filter(|(_, k)| *k == Kind::Word)
        .map(|(p, _)| fold(p))
        .collect()
}

/// Upper-cases the first letter, leaves the rest.
pub fn capitalised(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub fn lowered_first(word: &str) -> String {
    let mut chars = word.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}

pub fn starts_upper(word: &str) -> bool {
    word.chars().next().is_some_and(char::is_uppercase)
}

pub fn starts_lower(word: &str) -> bool {
    word.chars().next().is_some_and(char::is_lowercase)
}

/// Han and Hiragana, which are written without spaces and split into single characters.
pub fn is_dense(c: char) -> bool {
    matches!(c, '\u{3041}'..='\u{309F}' | '\u{3400}'..='\u{4DBF}' | '\u{4E00}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{323AF}' | '々')
}

/// Thai, Lao, Khmer and Myanmar: alphabets written without spaces between words.
pub fn is_unspaced(c: char) -> bool {
    matches!(c, '\u{0E00}'..='\u{0EFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}')
}

/// Number of words. Chinese and Japanese words average about two characters, Thai words about
/// four letters; counting single characters would make everyone there look twice as fast.
pub fn count_words(text: &str) -> u32 {
    let (mut count, mut dense, mut unspaced) = (0u32, 0u32, 0u32);
    let mut joined = false;
    for (piece, kind) in pieces(text) {
        let first = piece.chars().next().unwrap_or(' ');
        if kind == Kind::Word && is_dense(first) {
            dense += piece.chars().filter(|c| is_dense(*c)).count() as u32;
            continue;
        }
        if is_unspaced(first) {
            unspaced += piece.chars().filter(|c| c.is_alphabetic()).count() as u32;
            continue;
        }
        count += dense.div_ceil(2) + unspaced.div_ceil(4);
        (dense, unspaced) = (0, 0);
        match kind {
            // "well-known" is one word, as in every word processor.
            Kind::Word if joined => joined = false,
            Kind::Word => count += 1,
            Kind::Sign => joined = piece == "-" && count > 0 && !joined,
            Kind::Space => joined = false,
        }
    }
    count + dense.div_ceil(2) + unspaced.div_ceil(4)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_words_in_many_scripts() {
        for (text, words) in [
            ("", 0),
            ("  \n ", 0),
            ("Hello, world.", 2),
            ("I don't know, it's 3.5%", 5),
            ("a well-known fact", 3),
            ("one - two", 2),
            ("मैं कल आऊँगा", 3),
            ("你好世界", 2),
            ("我们明天三点开会。", 4),
            ("안녕하세요 여러분", 2),
            ("สวัสดีครับ", 2),
            ("مرحبا بالعالم", 2),
            ("👍 ok", 1),
        ] {
            assert_eq!(count_words(text), words, "{text}");
        }
    }

    #[test]
    fn pieces_join_back() {
        for text in ["a  b\r\n\r\nc…", "e\u{301}té 👩‍👩‍👧 x", "‏مرحبا، كيف؟"] {
            assert_eq!(pieces(text).map(|p| p.0).collect::<String>(), text);
        }
    }
}
