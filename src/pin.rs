//! Personal PIN and recovery master PIN. Only salted PBKDF2 hashes are ever stored.

use crate::model::Preferences;
use ring::pbkdf2;
use serde::{Deserialize, Serialize};
use std::num::NonZeroU32;

/// Digits in every PIN.
pub const PIN_LENGTH: usize = 4;
const SALT_LENGTH: usize = 16;
const HASH_LENGTH: usize = 32;
const ITERATIONS: NonZeroU32 = match NonZeroU32::new(60_000) {
    Some(value) => value,
    None => panic!("iterations must be non-zero"),
};

/// A PIN is exactly `PIN_LENGTH` ASCII digits.
pub fn is_valid(pin: &str) -> bool {
    pin.len() == PIN_LENGTH && pin.bytes().all(|byte| byte.is_ascii_digit())
}

/// A salted hash of one PIN, stored as hex text.
#[derive(Clone, Debug, PartialEq, Eq, Deserialize, Serialize)]
pub struct PinHash {
    salt: String,
    hash: String,
}

impl PinHash {
    pub fn new(pin: &str) -> Option<Self> {
        if !is_valid(pin) {
            return None;
        }
        let mut salt = [0u8; SALT_LENGTH];
        getrandom::getrandom(&mut salt).ok()?;
        let mut hash = [0u8; HASH_LENGTH];
        pbkdf2::derive(
            pbkdf2::PBKDF2_HMAC_SHA256,
            ITERATIONS,
            &salt,
            pin.as_bytes(),
            &mut hash,
        );
        Some(Self {
            salt: hex(&salt),
            hash: hex(&hash),
        })
    }

    pub fn verify(&self, pin: &str) -> bool {
        if !is_valid(pin) {
            return false;
        }
        let (Some(salt), Some(hash)) = (unhex(&self.salt), unhex(&self.hash)) else {
            return false;
        };
        pbkdf2::verify(
            pbkdf2::PBKDF2_HMAC_SHA256,
            ITERATIONS,
            &salt,
            pin.as_bytes(),
            &hash,
        )
        .is_ok()
    }

    fn is_well_formed(&self) -> bool {
        unhex(&self.salt).is_some_and(|salt| salt.len() == SALT_LENGTH)
            && unhex(&self.hash).is_some_and(|hash| hash.len() == HASH_LENGTH)
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn unhex(text: &str) -> Option<Vec<u8>> {
    if text.len() % 2 != 0 || !text.is_ascii() {
        return None;
    }
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).ok())
        .collect()
}

impl Preferences {
    pub fn pin_enabled(&self) -> bool {
        self.pin_personal.is_some()
    }

    /// Turns the PIN on. The master PIN, used only to recover a forgotten personal PIN,
    /// must differ from the personal one.
    pub fn enable_pin(&mut self, personal: &str, master: &str) -> bool {
        if self.pin_enabled() || personal == master {
            return false;
        }
        let (Some(personal), Some(master)) = (PinHash::new(personal), PinHash::new(master)) else {
            return false;
        };
        self.pin_personal = Some(personal);
        self.pin_master = Some(master);
        true
    }

    pub fn check_pin(&self, pin: &str) -> bool {
        self.pin_personal
            .as_ref()
            .is_some_and(|stored| stored.verify(pin))
    }

    pub fn check_master_pin(&self, pin: &str) -> bool {
        self.pin_master
            .as_ref()
            .is_some_and(|stored| stored.verify(pin))
    }

    /// Changes the personal PIN after checking the current one.
    pub fn change_pin(&mut self, current: &str, new: &str) -> bool {
        if !self.check_pin(current) || self.check_master_pin(new) {
            return false;
        }
        let Some(hash) = PinHash::new(new) else {
            return false;
        };
        self.pin_personal = Some(hash);
        true
    }

    /// The master PIN can only replace a forgotten personal PIN. It never opens the settings.
    pub fn reset_pin_with_master(&mut self, master: &str, new: &str) -> bool {
        if !self.check_master_pin(master) || self.check_master_pin(new) {
            return false;
        }
        let Some(hash) = PinHash::new(new) else {
            return false;
        };
        self.pin_personal = Some(hash);
        true
    }

    /// Turns the PIN off after checking the personal PIN.
    pub fn disable_pin(&mut self, pin: &str) -> bool {
        if !self.check_pin(pin) {
            return false;
        }
        self.pin_personal = None;
        self.pin_master = None;
        true
    }

    /// A damaged PIN record must never lock anyone out of the settings, so it is dropped.
    pub fn sanitize_pin(&mut self) {
        let personal_ok = self.pin_personal.as_ref().is_some_and(PinHash::is_well_formed);
        let master_ok = self.pin_master.as_ref().is_some_and(PinHash::is_well_formed);
        if !personal_ok {
            self.pin_personal = None;
            self.pin_master = None;
        } else if !master_ok {
            self.pin_master = None;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_four_ascii_digits_are_a_valid_pin() {
        for pin in ["0000", "1234", "9876"] {
            assert!(is_valid(pin));
        }
        for pin in ["", "123", "12345", "12a4", "١٢٣٤", " 123", "12 4", "-123"] {
            assert!(!is_valid(pin), "{pin:?}");
        }
        assert!(PinHash::new("12345").is_none());
    }

    #[test]
    fn hashes_verify_only_the_right_pin_and_use_a_fresh_salt() {
        let first = PinHash::new("2580").unwrap();
        let second = PinHash::new("2580").unwrap();
        assert!(first.verify("2580"));
        assert!(!first.verify("2581"));
        assert!(!first.verify("258"));
        assert_ne!(first, second);
        assert!(first.is_well_formed());
    }

    #[test]
    fn personal_and_master_pins_have_separate_jobs() {
        let mut preferences = Preferences::default();
        assert!(!preferences.pin_enabled());
        assert!(!preferences.check_pin("1111"));
        assert!(!preferences.enable_pin("1111", "1111"));
        assert!(!preferences.enable_pin("11", "2222"));
        assert!(!preferences.pin_enabled());
        assert!(preferences.enable_pin("1111", "9999"));
        assert!(preferences.pin_enabled());
        assert!(!preferences.enable_pin("3333", "4444"));
        assert!(preferences.check_pin("1111"));
        assert!(!preferences.check_pin("9999"));
        assert!(preferences.check_master_pin("9999"));
        assert!(!preferences.check_master_pin("1111"));
    }

    #[test]
    fn changing_and_resetting_the_personal_pin_follow_the_rules() {
        let mut preferences = Preferences::default();
        assert!(preferences.enable_pin("1111", "9999"));
        assert!(!preferences.change_pin("0000", "2222"));
        assert!(!preferences.change_pin("1111", "9999"));
        assert!(!preferences.change_pin("1111", "22"));
        assert!(preferences.change_pin("1111", "2222"));
        assert!(preferences.check_pin("2222"));
        assert!(!preferences.check_pin("1111"));
        assert!(!preferences.reset_pin_with_master("2222", "3333"));
        assert!(!preferences.reset_pin_with_master("9999", "9999"));
        assert!(preferences.reset_pin_with_master("9999", "3333"));
        assert!(preferences.check_pin("3333"));
        assert!(preferences.check_master_pin("9999"));
        assert!(!preferences.disable_pin("9999"));
        assert!(preferences.pin_enabled());
        assert!(preferences.disable_pin("3333"));
        assert!(!preferences.pin_enabled());
        assert!(!preferences.check_master_pin("9999"));
    }

    #[test]
    fn pins_survive_saving_and_old_files_have_none() {
        let old: Preferences = serde_json::from_str("{}").unwrap();
        assert!(!old.pin_enabled());
        let json = serde_json::to_value(&old).unwrap();
        assert!(json.get("pin_personal").is_none());
        assert!(json.get("pin_master").is_none());
        let mut preferences = Preferences::default();
        assert!(preferences.enable_pin("4821", "7305"));
        let loaded: Preferences =
            serde_json::from_slice(&serde_json::to_vec(&preferences).unwrap()).unwrap();
        assert!(loaded.check_pin("4821"));
        assert!(loaded.check_master_pin("7305"));
        assert!(!loaded.check_pin("7305"));
    }

    #[test]
    fn a_damaged_pin_record_is_dropped_instead_of_locking_the_settings() {
        let mut preferences = Preferences::default();
        assert!(preferences.enable_pin("1111", "9999"));
        let mut damaged = preferences.clone();
        damaged.pin_personal = Some(PinHash {
            salt: "zz".into(),
            hash: "00".into(),
        });
        damaged.sanitize();
        assert!(!damaged.pin_enabled());
        assert!(damaged.pin_master.is_none());
        let mut master_only = preferences.clone();
        master_only.pin_master = Some(PinHash {
            salt: "abc".into(),
            hash: String::new(),
        });
        master_only.sanitize();
        assert!(master_only.check_pin("1111"));
        assert!(master_only.pin_master.is_none());
        preferences.sanitize();
        assert!(preferences.check_pin("1111"));
        assert!(preferences.check_master_pin("9999"));
    }
}
