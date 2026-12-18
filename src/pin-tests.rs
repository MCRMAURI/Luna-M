use super::*;
use crate::pin_prompt::{Flow, Stage};

fn type_pin(state: &mut State, pin: &str) -> Vec<Effect> {
    let mut effects = vec![];
    for digit in pin.chars() {
        state.focus = Target::Key(digit.to_digit(10).unwrap() as usize);
        effects = state.activate();
    }
    effects
}

fn with_pin() -> State {
    let mut state = ready();
    assert!(state.preferences.enable_pin("1111", "9999"));
    state.open(0);
    state
}

#[test]
fn without_a_pin_nothing_is_locked() {
    let mut state = ready();
    state.open(0);
    state.focus = Target::TvSettings;
    assert_eq!(
        state.activate(),
        vec![Effect::Launch("com.palm.app.settings".into())]
    );
    state.open(2);
    assert_eq!(state.page, Page::Settings);
    assert!(state.pin_prompt.is_none());
}

#[test]
fn tv_settings_ask_for_the_pin_and_wrong_pins_do_not_open_them() {
    let mut state = with_pin();
    state.focus = Target::TvSettings;
    assert!(state.activate().is_empty());
    assert!(state.pin_prompt.is_some());
    assert!(type_pin(&mut state, "0000").is_empty());
    assert_eq!(state.pin_prompt.as_ref().unwrap().error, Some("pinWrong"));
    assert!(state.pin_prompt.as_ref().unwrap().entered.is_empty());
    assert!(type_pin(&mut state, "9999").is_empty());
    assert!(state.pin_prompt.is_some());
    assert_eq!(
        type_pin(&mut state, "1111"),
        vec![Effect::Launch("com.palm.app.settings".into())]
    );
    assert!(state.pin_prompt.is_none());
    assert!(!state.pin_token);
}

#[test]
fn the_lg_settings_app_is_locked_but_other_apps_open_freely() {
    let mut state = with_pin();
    let mut settings = state.inventory.apps[0].clone();
    settings.id = "com.palm.app.settings".into();
    settings.title = "Settings".into();
    state.inventory.apps.push(settings);
    state.focus = Target::App("com.palm.app.settings".into());
    assert!(state.activate().is_empty());
    assert!(state.pin_prompt.is_some());
    state.back();
    assert!(state.pin_prompt.is_none());
    let other = state.inventory.apps[0].id.clone();
    state.focus = Target::App(other.clone());
    assert_eq!(state.activate(), vec![Effect::Launch(other)]);
}

#[test]
fn the_luma_settings_open_after_the_pin_and_lock_again_after_leaving() {
    let mut state = with_pin();
    state.open(2);
    assert_ne!(state.page, Page::Settings);
    assert!(state.pin_prompt.is_some());
    type_pin(&mut state, "1111");
    assert_eq!(state.page, Page::Settings);
    state.open(0);
    state.open(2);
    assert_ne!(state.page, Page::Settings);
    assert!(state.pin_prompt.is_some());
    state.back();
    state.focus = Target::LumaSettings;
    assert!(state.activate().is_empty());
    assert!(state.pin_prompt.is_some());
    type_pin(&mut state, "1111");
    assert_eq!(state.page, Page::Settings);
}

#[test]
fn app_options_and_moving_favorites_ask_for_the_pin_every_time() {
    let mut state = with_pin();
    let id = state.inventory.apps[0].id.clone();
    state.preferences.favorites = Some(vec![id.clone()]);
    state.open(0);
    state.focus = Target::App(id.clone());
    state.options();
    assert!(state.pin_prompt.is_some());
    assert!(state.overlay.is_none());
    type_pin(&mut state, "1111");
    assert!(state.pin_prompt.is_none());
    assert!(matches!(
        state.overlay,
        Some(crate::state::Overlay::Options { .. })
    ));
    state.back();
    state.focus = Target::App(id.clone());
    state.options();
    assert!(state.pin_prompt.is_some());
    state.back();
    state.focus = Target::App(id.clone());
    state.hold();
    assert!(state.pin_prompt.is_some());
    assert!(state.moving.is_none());
    type_pin(&mut state, "1111");
    assert_eq!(state.moving, Some(id));
}

#[test]
fn settings_stay_open_without_asking_again_while_they_are_showing() {
    let mut state = with_pin();
    state.open(2);
    type_pin(&mut state, "1111");
    assert_eq!(state.page, Page::Settings);
    let id = state.inventory.apps[0].id.clone();
    state.focus = Target::App(id);
    state.options();
    assert!(state.pin_prompt.is_none());
}

#[test]
fn setting_up_changing_and_turning_off_the_pin_work_from_the_keypad() {
    let mut state = ready();
    state.start_pin_prompt(Flow::Setup, Stage::New);
    type_pin(&mut state, "1111");
    type_pin(&mut state, "2222");
    assert_eq!(state.pin_prompt.as_ref().unwrap().error, Some("pinMismatch"));
    type_pin(&mut state, "1111");
    type_pin(&mut state, "1111");
    type_pin(&mut state, "9999");
    assert!(type_pin(&mut state, "9999") == vec![Effect::Save]);
    assert!(state.pin_prompt.is_none());
    assert!(state.preferences.check_pin("1111"));
    assert!(state.preferences.check_master_pin("9999"));

    state.start_pin_prompt(Flow::Change, Stage::Current);
    type_pin(&mut state, "0000");
    assert_eq!(state.pin_prompt.as_ref().unwrap().error, Some("pinWrong"));
    type_pin(&mut state, "1111");
    type_pin(&mut state, "3333");
    assert_eq!(type_pin(&mut state, "3333"), vec![Effect::Save]);
    assert!(state.preferences.check_pin("3333"));

    state.start_pin_prompt(Flow::Disable, Stage::Current);
    assert_eq!(type_pin(&mut state, "3333"), vec![Effect::Save]);
    assert!(!state.preferences.pin_enabled());
}

#[test]
fn the_master_pin_only_resets_a_forgotten_personal_pin() {
    let mut state = with_pin();
    state.focus = Target::TvSettings;
    state.activate();
    state.focus = Target::Option(0);
    state.activate();
    assert_eq!(state.pin_prompt.as_ref().unwrap().stage, Stage::Master);
    type_pin(&mut state, "1111");
    assert_eq!(state.pin_prompt.as_ref().unwrap().error, Some("pinWrong"));
    type_pin(&mut state, "9999");
    type_pin(&mut state, "4444");
    assert_eq!(type_pin(&mut state, "4444"), vec![Effect::Save]);
    assert!(state.pin_prompt.is_none());
    assert!(state.preferences.check_pin("4444"));
    assert!(state.preferences.check_master_pin("9999"));
    assert!(!state.preferences.check_pin("9999"));
}

#[test]
fn back_cancels_the_keypad_and_restores_the_focus() {
    let mut state = with_pin();
    state.focus = Target::TvSettings;
    state.activate();
    assert_eq!(state.focus, Target::Key(5));
    state.focus = Target::Key(3);
    state.activate();
    assert_eq!(state.pin_prompt.as_ref().unwrap().entered, "3");
    state.focus = Target::Key(10);
    state.activate();
    assert!(state.pin_prompt.as_ref().unwrap().entered.is_empty());
    state.back();
    assert!(state.pin_prompt.is_none());
    assert_eq!(state.focus, Target::TvSettings);
    state.activate();
    state.focus = Target::Key(11);
    state.activate();
    assert!(state.pin_prompt.is_none());
}

#[test]
fn the_keypad_draws_every_key_and_the_forgot_button() {
    let mut state = with_pin();
    state.focus = Target::TvSettings;
    state.activate();
    for key in 0..=11usize {
        assert!(state.has_control(&Target::Key(key)), "key {key}");
    }
    assert!(state.has_control(&Target::Option(0)));
    assert!(!state.has_control(&Target::TvSettings));
}
