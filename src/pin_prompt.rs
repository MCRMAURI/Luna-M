//! Data for the on-screen PIN prompt. The logic lives in `state.rs`, the drawing in `view.rs`.

use crate::state::Target;

/// Settings row that sets up or changes the PIN.
pub const PIN_SETTING: usize = 40;
/// Settings row that turns the PIN off.
pub const PIN_DISABLE_SETTING: usize = 41;

/// What to do once the personal PIN has been accepted.
#[derive(Clone, Debug, PartialEq)]
pub enum Pending {
    Activate(Target),
    Options,
    Hold,
    OpenSettings,
}

#[derive(Clone, Debug, PartialEq)]
pub enum Flow {
    Unlock(Pending),
    Setup,
    Change,
    Disable,
    Recover,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Stage {
    Current,
    Master,
    New,
    ConfirmNew,
    NewMaster,
    ConfirmNewMaster,
}

#[derive(Clone, Debug)]
pub struct PinPrompt {
    pub flow: Flow,
    pub stage: Stage,
    /// Digits typed so far on the current step.
    pub entered: String,
    /// Value waiting to be repeated for confirmation.
    pub first: String,
    /// Personal PIN kept while the master PIN is chosen.
    pub personal: String,
    /// Current personal PIN already verified while changing it.
    pub current: String,
    /// Master PIN already verified while recovering.
    pub master: String,
    pub error: Option<&'static str>,
    pub restore: Target,
}

impl PinPrompt {
    pub fn new(flow: Flow, stage: Stage, restore: Target) -> Self {
        Self {
            flow,
            stage,
            entered: String::new(),
            first: String::new(),
            personal: String::new(),
            current: String::new(),
            master: String::new(),
            error: None,
            restore,
        }
    }

    pub fn title_key(&self) -> &'static str {
        if matches!(self.flow, Flow::Unlock(_)) {
            return "pinEnter";
        }
        match self.stage {
            Stage::Current => "pinCurrent",
            Stage::Master => "pinMasterEnter",
            Stage::New => "pinNew",
            Stage::ConfirmNew => "pinConfirm",
            Stage::NewMaster => "pinMasterNew",
            Stage::ConfirmNewMaster => "pinMasterConfirm",
        }
    }
}
