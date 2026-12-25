//! The speech models Talx offers. Few on purpose: each one is the best choice for somebody.
//!
//! Every file is pinned to a revision and a hash, so what is downloaded is what was tested.

pub(super) const HOST: &str = "https://huggingface.co/handy-computer";

#[derive(Clone, Debug)]
pub(super) struct Entry {
    pub id: &'static str,
    pub name: &'static str,
    pub blurb: &'static str,
    pub repo: &'static str,
    pub revision: &'static str,
    pub file: &'static str,
    pub bytes: u64,
    pub sha256: &'static str,
    /// Empty: about a hundred.
    pub languages: &'static [&'static str],
    pub language_note: &'static str,
    pub licence: &'static str,
    pub credit: &'static str,
    pub recommended: bool,
    pub streaming: bool,
}

pub(super) const MODELS: &[Entry] = &[
    Entry {
        id: "parakeet-tdt-0.6b-v3",
        name: "Parakeet v3",
        blurb: "Fast and accurate on almost any computer. The best start for English and other European languages.",
        repo: "parakeet-tdt-0.6b-v3-gguf",
        revision: "d8d8c32cb2017c57e5307767343e97870f8a7f53",
        file: "parakeet-tdt-0.6b-v3-Q4_K_M.gguf",
        bytes: 485_425_504,
        sha256: "b68557be1e3c40207fd7c4bd9d63f1d3316b963f15325bfb0cc16a8bb0ffd181",
        languages: &[
            "bg", "cs", "da", "de", "el", "en", "es", "et", "fi", "fr", "hr", "hu", "it", "lt", "lv", "mt", "nl", "pl", "pt", "ro", "ru", "sk", "sl",
            "sv", "uk",
        ],
        language_note: "25 European languages, recognised by itself.",
        licence: "CC BY 4.0",
        credit: "Parakeet TDT 0.6B v3 by NVIDIA",
        recommended: true,
        streaming: false,
    },
    Entry {
        id: "nemotron-3.5-asr-streaming-0.6b",
        name: "Nemotron 3.5",
        blurb: "The best choice for Hindi, and for switching between Hindi and English in one sentence.",
        repo: "nemotron-3.5-asr-streaming-0.6b-gguf",
        revision: "53ce288f69326b415aeef030cfcb02a08a8096dd",
        file: "nemotron-3.5-asr-streaming-0.6b-Q4_K_M.gguf",
        bytes: 495_831_520,
        sha256: "41c99fa5fb6f3d35f68e79adc3e755eca2232a8d921178bd647b71194792b8fd",
        languages: &[
            "ar", "bg", "cs", "da", "de", "en", "es", "et", "fi", "fr", "hi", "hr", "hu", "it", "ja", "ko", "nb", "nl", "pl", "pt", "ro", "ru", "sk",
            "sv", "tr", "uk", "vi", "zh",
        ],
        language_note: "28 languages, among them Hindi, Arabic, Japanese and Chinese.",
        licence: "OpenMDW 1.1",
        credit: "Nemotron 3.5 ASR Streaming 0.6B by NVIDIA",
        recommended: false,
        streaming: true,
    },
    Entry {
        id: "whisper-large-v3-turbo",
        name: "Whisper Large v3 Turbo",
        blurb: "Knows the most languages. Quick on a Mac with Apple silicon, slow on most other computers.",
        repo: "whisper-large-v3-turbo-gguf",
        revision: "18ada752005f5fddef499256f9a458d0b37a203a",
        file: "whisper-large-v3-turbo-Q5_K_M.gguf",
        bytes: 619_628_096,
        sha256: "06fc9923c09fb3ae878ea12c34d1be3ed18fad039ab14b4b045c7b6c40af56b2",
        languages: &[],
        language_note: "About 100 languages.",
        licence: "MIT",
        credit: "Whisper Large v3 Turbo by OpenAI",
        recommended: false,
        streaming: false,
    },
    Entry {
        id: "cohere-transcribe-2.0-nano",
        name: "Cohere Nano",
        blurb: "The fastest one, good for older laptops. Also knows Arabic, Chinese, Japanese, Korean and Vietnamese.",
        repo: "cohere-transcribe-2.0-nano-gguf",
        revision: "e964315c3683c5c767418452ccce0819f455ac11",
        file: "cohere-transcribe-2.0-nano-Q4_K_M.gguf",
        bytes: 334_728_224,
        sha256: "96685bb54510d43e6cd7c729d02931a232466721cc4de3cec5d5d4f3438bcf81",
        languages: &["ar", "de", "el", "en", "es", "fr", "it", "ja", "ko", "nl", "pl", "pt", "vi", "zh"],
        language_note: "14 languages.",
        licence: "Apache 2.0",
        credit: "Transcribe 2.0 Nano by Cohere",
        recommended: false,
        streaming: false,
    },
    Entry {
        id: "whisper-small",
        name: "Whisper Small",
        blurb: "Many languages in a smaller download. Less exact than the large one.",
        repo: "whisper-small-gguf",
        revision: "4afdc7942ecf1997f359deae48a63506b062eac4",
        file: "whisper-small-Q8_0.gguf",
        bytes: 269_751_136,
        sha256: "9b9c8811bbcc82a7766f0fb0925614bdacb0923b2cc630daeac17108b655b860",
        languages: &[],
        language_note: "About 100 languages.",
        licence: "Apache 2.0",
        credit: "Whisper Small by OpenAI",
        recommended: false,
        streaming: false,
    },
    Entry {
        id: "whisper-base",
        name: "Whisper Base",
        blurb: "Very small and light on memory. For old computers and simple English.",
        repo: "whisper-base-gguf",
        revision: "42fcd2077de47c36d779309e0e91b76ec620f56d",
        file: "whisper-base-Q8_0.gguf",
        bytes: 84_962_880,
        sha256: "81c069428bc8a24551a8169cf31cf09bcfd9d4cf50389ae281323c9aa9648c81",
        languages: &[],
        language_note: "About 100 languages, but only good at the large ones. Not for Hindi.",
        licence: "Apache 2.0",
        credit: "Whisper Base by OpenAI",
        recommended: false,
        streaming: false,
    },
];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_setting_names_a_model_that_exists() {
        let default = talx_core::Settings::default().speech.local_model;
        assert!(MODELS.iter().any(|model| model.id == default && model.recommended));
        for model in MODELS {
            assert!(model.sha256.len() == 64 && model.revision.len() == 40, "{}", model.id);
            assert_eq!(
                MODELS.iter().filter(|other| other.id == model.id || other.file == model.file).count(),
                1,
                "{}",
                model.id
            );
        }
    }
}
