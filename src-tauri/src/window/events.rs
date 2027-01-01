use super::*;
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Host {
    Windows,
    Linux,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Show {
    Passive,
    Active,
    Interactive,
    Composer,
}
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Status {
    pub visible: bool,
    pub focused: bool,
    pub minimized: bool,
}
#[derive(Debug, PartialEq)]
pub enum Event {
    Running(bool),
    GameForeground(bool),
    Show(Show),
    Hide {
        explicit: bool,
    },
    Minimize,
    ToggleMaximize,
    ReturnFocus,
    Confirm(Status),
    Activation {
        generation: Id,
        result: Result<Owner, WindowError>,
    },
    Panel(Panel),
    Pointer(PointerMode),
    ToggleManual,
    /// A page asks for its updates.
    Subscribed,
    Layout(Measurement),
    Applied {
        generation: Id,
        success: bool,
    },
    Gesture(Gesture),
    /// The physical pointer position that `Effect::Track` asked for.
    Dragged {
        x: f64,
        y: f64,
    },
    Preset(Bounds),
    /// The default size in the center of the present monitor.
    Reset,
    Size {
        width: u32,
        height: u32,
    },
    Observed {
        rect: PhysicalRect,
        maximized_or_snapped: bool,
    },
    Readback {
        generation: Id,
        rect: Option<PhysicalRect>,
    },
    Monitors(Vec<Monitor>),
    Probe,
    Output {
        generation: Id,
        game_origin: Option<(i32, i32)>,
    },
    Collapse(u32),
    Settled(Id),
    Expand,
    Wake,
    RendererExited,
    Deadline,
    Shutdown,
}
#[derive(Debug, PartialEq)]
pub enum Effect {
    ShowPassive,
    Hide,
    Minimize,
    Restore,
    ToggleMaximize,
    Topmost(bool),
    Activate {
        target: Target,
        generation: Id,
    },
    ActivationFailed(Target, WindowError),
    FocusWebview,
    FocusComposer,
    Blur,
    Wake,
    Apply {
        generation: Id,
        surface: InputSurface,
    },
    Focusable(bool),
    Remeasure,
    Ready,
    Context(types::InputContext),
    Limits {
        min: (u32, u32),
        max: Option<(u32, u32)>,
    },
    Place(PhysicalRect),
    Begin(GestureMode),
    Track,
    Persist(Bounds),
    Observe,
    Readback(Id),
    SizeResult(Option<Bounds>),
    Probe(Id),
    SharedOutput(Option<bool>),
    Reconcile(bool),
    Reload,
    /// Frees the memory of the page until `Reload`.
    Unload,
}
