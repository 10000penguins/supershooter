//! What a platform (handheld or desktop) reports about the controls.

#[derive(Clone, Copy, Default, Debug, PartialEq)]
pub struct Controls {
    /// Each in -1.0..=1.0.
    pub dx: f32,
    pub dy: f32,
    pub brace: bool,
    pub start: bool,
    /// Choose something in a menu.
    pub confirm: bool,
    /// Leave a menu.
    pub back: bool,
    pub quit: bool,
}
