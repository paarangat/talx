//! Decides whether a writing model's answer can be trusted to say what you said.

/// `Err` carries one plain sentence for the interface, such as
/// "The writing model dropped a number, so Talx kept your words."
pub fn check(_heard: &str, _answer: &str, _strength: crate::Strength) -> Result<(), String> {
    todo!()
}
