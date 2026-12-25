//! Puts segments back together and takes out what engines invent when there is nothing to hear.

use crate::Transcript;

pub(super) fn join(parts: Vec<Transcript>, engine: String) -> Transcript {
    let language = parts.iter().filter(|part| part.language.is_some()).max_by_key(|part| part.text.len());
    let language = language.and_then(|part| part.language.clone());
    let text = parts.iter().fold(String::new(), |text, part| append(text, &part.text));
    Transcript { text, language, engine }
}

/// Chinese, Japanese, Thai and their neighbours do not put spaces between words.
pub(super) fn append(mut text: String, next: &str) -> String {
    let next = next.trim();
    if let (Some(last), Some(first)) = (text.chars().last(), next.chars().next()) {
        if !spaceless(last) && !spaceless(first) {
            text.push(' ');
        }
    }
    text + next
}

fn spaceless(c: char) -> bool {
    matches!(c,
        '\u{0E00}'..='\u{0EFF}' | '\u{1000}'..='\u{109F}' | '\u{1780}'..='\u{17FF}' // Thai, Lao, Myanmar, Khmer
        | '\u{3000}'..='\u{30FF}' | '\u{3400}'..='\u{9FFF}' | '\u{F900}'..='\u{FAFF}' | '\u{20000}'..='\u{323AF}' // Japanese and Chinese
        | '\u{FF00}'..='\u{FF9F}' // their punctuation
    )
}

/// Endings of videos these engines learned from. Only trust this when there was almost no
/// speech; somebody may really dictate one of them.
pub(super) fn is_invented(text: &str) -> bool {
    let bare = bare(text);
    bare.contains("amaraorg") || INVENTED.iter().any(|&known| self::bare(known) == bare)
}

fn bare(text: &str) -> String {
    text.chars().filter(|c| c.is_alphanumeric()).flat_map(char::to_lowercase).collect()
}

const INVENTED: &[&str] = &[
    "Thank you for watching",
    "Thank you so much for watching",
    "Thanks for watching",
    "Thank you for watching, please subscribe",
    "Please subscribe to my channel",
    "Please like and subscribe",
    "Don't forget to like and subscribe",
    "Transcription by CastingWords",
    "Untertitelung des ZDF",
    "Untertitelung des ZDF, 2020",
    "Untertitel im Auftrag des ZDF für funk, 2017",
    "Vielen Dank fürs Zuschauen",
    "Vielen Dank für's Zuschauen",
    "Merci d'avoir regardé cette vidéo",
    "Sous-titrage Société Radio-Canada",
    "Sous-titrage ST' 501",
    "Gracias por ver el video",
    "Obrigado por assistir",
    "Grazie per la visione",
    "Bedankt voor het kijken",
    "Dziękuję za oglądanie",
    "Altyazı M.K.",
    "İzlediğiniz için teşekkür ederim",
    "Продолжение следует",
    "Спасибо за просмотр",
    "Субтитры сделал DimaTorzok",
    "Субтитры создавал DimaTorzok",
    "ご視聴ありがとうございました",
    "시청해주셔서 감사합니다",
    "谢谢观看",
    "謝謝觀看",
    "请不吝点赞 订阅 转发 打赏支持明镜与点点栏目",
    "請不吝點贊 訂閱 轉發 打賞支持明鏡與點點欄目",
];

#[cfg(test)]
mod tests {
    use super::*;

    fn joined(parts: &[&str]) -> String {
        parts.iter().fold(String::new(), |text, part| append(text, part))
    }

    #[test]
    fn spaces_go_where_the_language_wants_them() {
        assert_eq!(
            joined(&["Hello there.", " How are you? ", "", "Fine."]),
            "Hello there. How are you? Fine."
        );
        assert_eq!(
            joined(&["今日はいい天気です。", "散歩に行きます", "コーヒー"]),
            "今日はいい天気です。散歩に行きますコーヒー"
        );
        assert_eq!(joined(&["안녕하세요.", "반갑습니다."]), "안녕하세요. 반갑습니다.");
        assert_eq!(joined(&["नमस्ते।", "आप कैसे हैं?"]), "नमस्ते। आप कैसे हैं?");
        assert_eq!(joined(&["สวัสดี", "ครับ"]), "สวัสดีครับ");
    }

    #[test]
    fn video_endings_are_known_and_real_words_are_not_touched() {
        for invented in
            ["Thanks for watching!", " Untertitel der Amara.org-Community", "ご視聴ありがとうございました。"]
        {
            assert!(is_invented(invented), "{invented}");
        }
        for real in ["Thank you.", "Thanks for watching the kids", "Yes", ""] {
            assert!(!is_invented(real), "{real}");
        }
    }
}
