//! Every provider names languages in its own way, and refuses the ones it does not know.

/// Two-letter code, three-letter code, the name Whisper answers with, the regional code Gemini
/// wants (empty when Gemini does not list the language).
const TABLE: &[(&str, &str, &str, &str)] = &[
    ("af", "afr", "Afrikaans", "af-ZA"),
    ("am", "amh", "Amharic", "am-ET"),
    ("ar", "ara", "Arabic", "ar-EG"),
    ("as", "asm", "Assamese", "as-IN"),
    ("az", "aze", "Azerbaijani", "az-AZ"),
    ("be", "bel", "Belarusian", "be-BY"),
    ("bg", "bul", "Bulgarian", "bg-BG"),
    ("bn", "ben", "Bengali", "bn-BD"),
    ("bs", "bos", "Bosnian", "bs-BA"),
    ("ca", "cat", "Catalan", "ca-ES"),
    ("cs", "ces", "Czech", "cs-CZ"),
    ("cy", "cym", "Welsh", ""),
    ("da", "dan", "Danish", "da-DK"),
    ("de", "deu", "German", "de-DE"),
    ("el", "ell", "Greek", "el-GR"),
    ("en", "eng", "English", "en-US"),
    ("es", "spa", "Spanish", "es-419"),
    ("et", "est", "Estonian", "et-EE"),
    ("eu", "eus", "Basque", ""),
    ("fa", "fas", "Persian", "fa-IR"),
    ("fi", "fin", "Finnish", "fi-FI"),
    ("fr", "fra", "French", "fr-FR"),
    ("gl", "glg", "Galician", "gl-ES"),
    ("gu", "guj", "Gujarati", "gu-IN"),
    ("he", "heb", "Hebrew", "he-IL"),
    ("hi", "hin", "Hindi", "hi-IN"),
    ("hr", "hrv", "Croatian", "hr-HR"),
    ("hu", "hun", "Hungarian", "hu-HU"),
    ("hy", "hye", "Armenian", "hy-AM"),
    ("id", "ind", "Indonesian", "id-ID"),
    ("is", "isl", "Icelandic", "is-IS"),
    ("it", "ita", "Italian", "it-IT"),
    ("ja", "jpn", "Japanese", "ja-JP"),
    ("ka", "kat", "Georgian", "ka-GE"),
    ("kk", "kaz", "Kazakh", "kk-KZ"),
    ("km", "khm", "Khmer", "km-KH"),
    ("kn", "kan", "Kannada", "kn-IN"),
    ("ko", "kor", "Korean", "ko-KR"),
    ("lb", "ltz", "Luxembourgish", ""),
    ("lt", "lit", "Lithuanian", "lt-LT"),
    ("lv", "lav", "Latvian", "lv-LV"),
    ("mk", "mkd", "Macedonian", "mk-MK"),
    ("ml", "mal", "Malayalam", "ml-IN"),
    ("mn", "mon", "Mongolian", "mn-MN"),
    ("mr", "mar", "Marathi", "mr-IN"),
    ("ms", "msa", "Malay", "ms-MY"),
    ("mt", "mlt", "Maltese", "mt-MT"),
    ("my", "mya", "Myanmar", "my-MM"),
    ("ne", "nep", "Nepali", "ne-NP"),
    ("nl", "nld", "Dutch", "nl-NL"),
    ("no", "nor", "Norwegian", "nb-NO"),
    ("or", "ori", "Odia", "or-IN"),
    ("pa", "pan", "Punjabi", "pa-IN"),
    ("pl", "pol", "Polish", "pl-PL"),
    ("pt", "por", "Portuguese", "pt-BR"),
    ("ro", "ron", "Romanian", "ro-RO"),
    ("ru", "rus", "Russian", "ru-RU"),
    ("sk", "slk", "Slovak", "sk-SK"),
    ("sl", "slv", "Slovenian", "sl-SI"),
    ("sq", "sqi", "Albanian", ""),
    ("sr", "srp", "Serbian", "sr-RS"),
    ("su", "sun", "Sundanese", ""),
    ("sv", "swe", "Swedish", "sv-SE"),
    ("sw", "swa", "Swahili", "sw-KE"),
    ("ta", "tam", "Tamil", ""),
    ("te", "tel", "Telugu", "te-IN"),
    ("th", "tha", "Thai", "th-TH"),
    ("tl", "fil", "Tagalog", "fil-PH"),
    ("tr", "tur", "Turkish", "tr-TR"),
    ("uk", "ukr", "Ukrainian", "uk-UA"),
    ("ur", "urd", "Urdu", ""),
    ("uz", "uzb", "Uzbek", "uz-UZ"),
    ("vi", "vie", "Vietnamese", "vi-VN"),
    ("xh", "xho", "Xhosa", ""),
    ("yue", "yue", "Cantonese", "yue-Hant-HK"),
    ("zh", "zho", "Chinese", "cmn-Hans-CN"),
    ("zu", "zul", "Zulu", ""),
];

const DEEPGRAM: &str = "af ar be bn bs bg ca zh hr cs da nl en et fi fr gl de el gu he hi hu id it ja kn ko lv lt mk ms mr no fa pl pt ro ru sr sk sl es sv tl ta te th tr uk vi xh zu";
const ASSEMBLYAI: &str =
    "en es de fr it pt tr nl sv no da fi hi vi he ur ko ca gl ru ro et fa yue af mr zu xh ar ja zh";
const MISTRAL: &str = "ar bn bg my yue ca zh cs da nl en et tl fi fr de el gu hi hu is id it ja kn km ko lv lt lb mk ms ml mt mr no or fa pl pt pa ro ru sr sk sl es sv ta te th tr uk vi";
/// Refused by Mistral when several languages are given.
const MISTRAL_ALONE: &str = "hi ur pa mr gu";
const SONIOX: &str = "af sq ar az eu be bn bs bg ca zh hr cs da nl en et fi fr gl de el gu he hi hu is id it ja kn kk ko lv lt mk ms ml mr no fa pl pt pa ro ru sr sk sl es su sw sv tl ta te th tr uk ur uz vi cy";

/// "pt-BR" → "pt", "nb" → "no".
fn base(code: &str) -> String {
    let code = code
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    match code.as_str() {
        "nb" | "nn" => "no",
        "fil" => "tl",
        "cmn" => "zh",
        "iw" => "he",
        "in" => "id",
        other => other,
    }
    .to_owned()
}

/// Two-letter codes without repeats, in the order you chose.
pub(super) fn codes(languages: &[String]) -> Vec<String> {
    let mut codes: Vec<String> = vec![];
    for code in languages
        .iter()
        .map(|language| base(language))
        .filter(|code| !code.is_empty())
    {
        if !codes.contains(&code) {
            codes.push(code);
        }
    }
    codes
}

/// The chosen languages, or none when the list lacks one of them: naming only some of your
/// languages would push the others out.
fn known(languages: &[String], list: &str) -> Vec<String> {
    let codes = codes(languages);
    let all = codes
        .iter()
        .all(|code| list.split(' ').any(|known| known == code));
    if all {
        codes
    } else {
        vec![]
    }
}

/// For providers that take one language or nothing.
pub(super) fn only_one(languages: &[String]) -> Option<String> {
    let mut codes = codes(languages);
    (codes.len() == 1 && codes[0].len() == 2).then(|| codes.remove(0))
}

/// Query pairs. English and Chinese keep their region, because it decides the spelling.
pub(super) fn deepgram(languages: &[String]) -> Vec<(&'static str, String)> {
    const REGIONAL: &[&str] = &[
        "en-US", "en-GB", "en-AU", "en-NZ", "en-IN", "zh-CN", "zh-HK",
    ];
    if let [only] = languages {
        if let Some(region) = REGIONAL
            .iter()
            .find(|region| region.eq_ignore_ascii_case(only))
        {
            return vec![("language", (*region).to_owned())];
        }
    }
    let mut codes = known(languages, DEEPGRAM);
    if codes.len() == 1 {
        return vec![("language", codes.remove(0))];
    }
    let mut pairs = vec![("language", "multi".to_owned())];
    pairs.extend(codes.into_iter().map(|code| ("language_hint", code)));
    pairs
}

pub(super) fn assemblyai(languages: &[String]) -> Vec<String> {
    match languages {
        [only] if only.eq_ignore_ascii_case("en-GB") => vec!["en_uk".into()],
        [only] if only.eq_ignore_ascii_case("en-AU") => vec!["en_au".into()],
        _ => known(languages, ASSEMBLYAI),
    }
}

/// One goes out as `language`, two to five as `languages`.
pub(super) fn mistral(languages: &[String]) -> Vec<String> {
    let codes = known(languages, MISTRAL);
    let refused = codes.len() > 5
        || codes.len() > 1
            && codes
                .iter()
                .any(|code| MISTRAL_ALONE.split(' ').any(|alone| alone == code));
    if refused {
        vec![]
    } else {
        codes
    }
}

pub(super) fn soniox(languages: &[String]) -> Vec<String> {
    known(languages, SONIOX)
}

pub(super) fn gemini(languages: &[String]) -> Vec<String> {
    const REGIONAL: &[&str] = &[
        "en-GB", "en-IN", "en-US", "pt-BR", "pt-PT", "es-419", "es-US",
    ];
    let mut out: Vec<String> = vec![];
    for language in languages {
        let region = REGIONAL
            .iter()
            .find(|region| region.eq_ignore_ascii_case(language));
        let code = region
            .copied()
            .or_else(|| row(&base(language)).map(|row| row.3))
            .unwrap_or_default();
        if code.is_empty() {
            return vec![];
        }
        if !out.iter().any(|seen| seen == code) {
            out.push(code.to_owned());
        }
    }
    out
}

fn row(code: &str) -> Option<&'static (&'static str, &'static str, &'static str, &'static str)> {
    TABLE.iter().find(|row| row.0 == code)
}

/// What a provider heard ("English", "eng", "en-US") as a short code.
pub(super) fn heard(said: &str) -> Option<String> {
    if let Some(row) = TABLE
        .iter()
        .find(|row| row.2.eq_ignore_ascii_case(said) || row.1.eq_ignore_ascii_case(said))
    {
        return Some(row.0.to_owned());
    }
    row(&base(said)).map(|row| row.0.to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn list(codes: &[&str]) -> Vec<String> {
        codes.iter().map(|code| (*code).to_owned()).collect()
    }

    #[test]
    fn each_provider_gets_codes_it_accepts() {
        assert_eq!(only_one(&list(&["pt-BR"])).as_deref(), Some("pt"));
        assert_eq!(only_one(&list(&["en", "hi"])), None);
        assert_eq!(only_one(&list(&["en-US", "en-GB"])).as_deref(), Some("en"));

        assert_eq!(deepgram(&[]), [("language", "multi".into())]);
        assert_eq!(deepgram(&list(&["en-GB"])), [("language", "en-GB".into())]);
        assert_eq!(
            deepgram(&list(&["en", "hi"])),
            [
                ("language", "multi".into()),
                ("language_hint", "en".into()),
                ("language_hint", "hi".into())
            ]
        );
        // Welsh is not on Deepgram's list and would get the whole recording refused.
        assert_eq!(
            deepgram(&list(&["en", "cy"])),
            [("language", "multi".into())]
        );

        assert_eq!(mistral(&list(&["hi"])), ["hi"]);
        assert_eq!(mistral(&list(&["en", "fr"])), ["en", "fr"]);
        assert!(mistral(&list(&["en", "hi"])).is_empty());

        assert_eq!(
            gemini(&list(&["hi", "en-GB", "zh"])),
            ["hi-IN", "en-GB", "cmn-Hans-CN"]
        );
        assert!(gemini(&list(&["en", "ta"])).is_empty());
        assert_eq!(soniox(&list(&["nb", "en-US"])), ["no", "en"]);
        assert_eq!(assemblyai(&list(&["en-GB"])), ["en_uk"]);
    }

    #[test]
    fn understands_every_way_of_naming_a_language() {
        for said in ["English", "english", "eng", "en", "en-US"] {
            assert_eq!(heard(said).as_deref(), Some("en"), "{said}");
        }
        assert_eq!(heard("cmn-Hans-CN").as_deref(), Some("zh"));
        assert_eq!(heard("klingon"), None);
    }
}
