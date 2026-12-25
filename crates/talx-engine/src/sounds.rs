//! Four short sounds.

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Start,
    Stop,
    Written,
    Problem,
}

/// Returns at once; plays on its own thread. `volume` from 0.0 to 1.0.
pub fn play(_sound: Sound, _volume: f32) {
    todo!()
}
