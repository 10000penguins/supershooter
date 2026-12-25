//! What a platform (handheld or desktop) reports about the controls.

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Controls {
    /// Each in -1.0..=1.0.
    pub dx: f32,
    pub dy: f32,
    pub focus: bool,
    pub start: bool,
    pub quit: bool,
}
