//! PIN keypad logic: unlocking, setting up, changing, turning off and recovering the PIN.

use super::*;

impl State {
    /// Shows the PIN keypad over whatever is on screen.
    pub fn start_pin_prompt(
        &mut self,
        flow: crate::pin_prompt::Flow,
        stage: crate::pin_prompt::Stage,
    ) {
        self.pin_prompt = Some(crate::pin_prompt::PinPrompt::new(
            flow,
            stage,
            self.focus.clone(),
        ));
        self.focus = Target::Key(5);
        self.pressed = None;
        self.dirty = true;
    }

    pub fn close_pin_prompt(&mut self) {
        if let Some(prompt) = self.pin_prompt.take() {
            self.focus = prompt.restore;
        }
        self.pressed = None;
        self.dirty = true;
    }

    /// True when a PIN-protected action may go ahead now. Otherwise the PIN keypad is
    /// shown and the action runs again once the PIN is right.
    pub fn pin_allows(&mut self, pending: crate::pin_prompt::Pending) -> bool {
        if !self.preferences.pin_enabled()
            || self.pin_token
            || (self.pin_settings_unlocked && self.page == Page::Settings)
        {
            return true;
        }
        if self.pin_prompt.is_none() {
            self.start_pin_prompt(
                crate::pin_prompt::Flow::Unlock(pending),
                crate::pin_prompt::Stage::Current,
            );
        }
        false
    }

    /// Guards the entries to the Luma settings, the TV settings and the LG settings app.
    pub fn pin_guard_activation(&mut self) -> Option<Vec<Effect>> {
        let guarded = match &self.focus {
            Target::LumaSettings
            | Target::PairingShortcut
            | Target::GuestWifiSettings
            | Target::TvSettings => true,
            Target::App(id) | Target::DockApp(id) => {
                id == "com.palm.app.settings" && !self.managing_apps()
            }
            _ => false,
        };
        if guarded
            && !self.pin_allows(crate::pin_prompt::Pending::Activate(self.focus.clone()))
        {
            return Some(vec![]);
        }
        None
    }

    pub fn pin_activate(&mut self) -> Vec<Effect> {
        match self.focus.clone() {
            Target::Key(key @ 0..=9) => self.pin_digit(char::from(b'0' + key as u8)),
            Target::Key(10) => {
                if let Some(prompt) = self.pin_prompt.as_mut() {
                    prompt.entered.pop();
                    prompt.error = None;
                }
                self.dirty = true;
                vec![]
            }
            Target::Key(11) => {
                self.close_pin_prompt();
                vec![]
            }
            Target::Option(0) => {
                if let Some(prompt) = self.pin_prompt.as_mut()
                    && matches!(prompt.flow, crate::pin_prompt::Flow::Unlock(_))
                {
                    prompt.flow = crate::pin_prompt::Flow::Recover;
                    prompt.stage = crate::pin_prompt::Stage::Master;
                    prompt.entered.clear();
                    prompt.error = None;
                    self.focus = Target::Key(5);
                }
                self.dirty = true;
                vec![]
            }
            _ => vec![],
        }
    }

    pub fn pin_digit(&mut self, digit: char) -> Vec<Effect> {
        let Some(prompt) = self.pin_prompt.as_mut() else {
            return vec![];
        };
        if !digit.is_ascii_digit() || prompt.entered.len() >= crate::pin::PIN_LENGTH {
            return vec![];
        }
        prompt.entered.push(digit);
        prompt.error = None;
        let full = prompt.entered.len() == crate::pin::PIN_LENGTH;
        self.dirty = true;
        if full { self.pin_submit() } else { vec![] }
    }

    fn pin_finish(&mut self, notice_key: &'static str, restore: Target) -> Vec<Effect> {
        self.focus = restore;
        self.pressed = None;
        self.dirty = true;
        self.notify(self.preferences.language.t(notice_key));
        vec![Effect::Save]
    }

    fn pin_unlocked(&mut self, pending: crate::pin_prompt::Pending) -> Vec<Effect> {
        use crate::pin_prompt::Pending;
        self.pin_token = true;
        let effects = match pending {
            Pending::Activate(target) => {
                if matches!(
                    target,
                    Target::LumaSettings | Target::PairingShortcut | Target::GuestWifiSettings
                ) {
                    self.pin_settings_unlocked = true;
                }
                self.focus = target;
                self.activate()
            }
            Pending::Options => {
                self.options();
                vec![]
            }
            Pending::Hold => {
                self.hold();
                vec![]
            }
            Pending::OpenSettings => {
                self.pin_settings_unlocked = true;
                self.open(2);
                vec![]
            }
        };
        self.pin_token = false;
        self.pressed = None;
        self.dirty = true;
        effects
    }

    fn pin_submit(&mut self) -> Vec<Effect> {
        use crate::pin_prompt::{Flow, Stage};
        let Some(mut prompt) = self.pin_prompt.take() else {
            return vec![];
        };
        let entered = std::mem::take(&mut prompt.entered);
        match (prompt.flow.clone(), prompt.stage) {
            (Flow::Unlock(pending), _) => {
                if self.preferences.check_pin(&entered) {
                    self.focus = prompt.restore.clone();
                    return self.pin_unlocked(pending);
                }
                prompt.error = Some("pinWrong");
            }
            (Flow::Disable, _) => {
                if self.preferences.disable_pin(&entered) {
                    return self.pin_finish("pinDisabled", prompt.restore);
                }
                prompt.error = Some("pinWrong");
            }
            (Flow::Change, Stage::Current) => {
                if self.preferences.check_pin(&entered) {
                    prompt.current = entered;
                    prompt.stage = Stage::New;
                } else {
                    prompt.error = Some("pinWrong");
                }
            }
            (Flow::Recover, Stage::Master) => {
                if self.preferences.check_master_pin(&entered) {
                    prompt.master = entered;
                    prompt.stage = Stage::New;
                } else {
                    prompt.error = Some("pinWrong");
                }
            }
            (_, Stage::New) => {
                prompt.first = entered;
                prompt.stage = Stage::ConfirmNew;
            }
            (flow, Stage::ConfirmNew) => {
                if entered != prompt.first {
                    prompt.error = Some("pinMismatch");
                    prompt.stage = Stage::New;
                    prompt.first.clear();
                } else {
                    match flow {
                        Flow::Setup => {
                            prompt.personal = entered;
                            prompt.first.clear();
                            prompt.stage = Stage::NewMaster;
                        }
                        Flow::Change => {
                            if self.preferences.change_pin(&prompt.current, &entered) {
                                return self.pin_finish("pinSaved", prompt.restore);
                            }
                            prompt.error = Some("pinSame");
                            prompt.stage = Stage::New;
                            prompt.first.clear();
                        }
                        Flow::Recover => {
                            if self
                                .preferences
                                .reset_pin_with_master(&prompt.master, &entered)
                            {
                                return self.pin_finish("pinReset", prompt.restore);
                            }
                            prompt.error = Some("pinSame");
                            prompt.stage = Stage::New;
                            prompt.first.clear();
                        }
                        _ => {}
                    }
                }
            }
            (Flow::Setup, Stage::NewMaster) => {
                prompt.first = entered;
                prompt.stage = Stage::ConfirmNewMaster;
            }
            (Flow::Setup, Stage::ConfirmNewMaster) => {
                if entered != prompt.first {
                    prompt.error = Some("pinMismatch");
                    prompt.stage = Stage::NewMaster;
                    prompt.first.clear();
                } else if self.preferences.enable_pin(&prompt.personal, &entered) {
                    return self.pin_finish("pinSaved", prompt.restore);
                } else {
                    prompt.error = Some("pinSame");
                    prompt.stage = Stage::NewMaster;
                    prompt.first.clear();
                }
            }
            _ => {}
        }
        self.pin_prompt = Some(prompt);
        self.focus = Target::Key(5);
        self.dirty = true;
        vec![]
    }
}
