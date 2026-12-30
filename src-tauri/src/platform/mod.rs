#[cfg(feature = "desktop")]
mod builds;
#[cfg(target_os = "linux")]
pub mod linux;
#[cfg(windows)]
pub mod windows;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct GameSample {
    /// Not empty while the game runs.
    pub pids: Vec<u32>,
    pub input_grab: Option<InputGrab>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum InputGrab {
    ForceGrabCursor,
    Fullscreen,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum DetectionError {
    Unavailable,
    Incomplete,
}

pub trait GameDetector: Send {
    fn sample(&mut self) -> Result<GameSample, DetectionError>;
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Owner {
    Game,
    Overlay,
    Other,
    /// A successful sample without an identity, such as an empty window class on Linux.
    Unidentified,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Target {
    Overlay,
    Game,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PhysicalRect {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum InputSurface {
    Empty,
    Whole,
    /// Client coordinates.
    Regions(Vec<PhysicalRect>),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WindowError {
    Unsupported,
    Denied,
    NotFound,
    TimedOut,
    Native(i32),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum AppliedState {
    Elevated,
    Ordinary,
}

/// All calls run on the main thread. Use only these methods to change visibility, stacking,
/// input and activation of the overlay window.
pub trait OverlayWindow {
    fn show_passive(&self) -> Result<(), WindowError>;
    fn hide(&self) -> Result<(), WindowError>;
    fn minimize(&self) -> Result<(), WindowError>;
    fn restore(&self) -> Result<(), WindowError>;
    fn toggle_maximize(&self) -> Result<(), WindowError>;
    fn set_topmost(&self, enabled: bool) -> Result<(), WindowError>;
    /// False while manual click-through is on, so that a click or Alt+Tab cannot take focus.
    fn set_focusable(&self, enabled: bool) -> Result<(), WindowError>;
    /// Returns after the request. Later foreground samples show the result.
    fn activate(&self, target: Target) -> Result<(), WindowError>;
    fn apply(&self, surface: InputSurface) -> Result<(), WindowError>;
}

/// Runs on a worker, because a Linux helper can block for 500 ms.
pub trait ForegroundSampler: Send {
    fn sample(&mut self) -> Result<Owner, WindowError>;
}

pub trait OutputStacking {
    fn reconcile(&self, wanted: bool) -> Result<AppliedState, WindowError>;
}
