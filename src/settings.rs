//! What the player enters, how it is checked and how it is kept.

use std::net::IpAddr;

use sc_telemetry_client::{Passphrase, PassphraseError};

use crate::layout::{self, Panel};

/// Where the game listens when it runs on the same computer.
pub const DEFAULT_ADDRESS: &str = "127.0.0.1:2942";
const DEFAULT_PORT: u16 = 2942;

const KEY_ADDRESS: &str = "address";
const KEY_SECRET: &str = "passphrase_protected";
const KEY_ON_TOP: &str = "always_on_top";
const KEY_SHARED: &str = "shared_with_tablet";
const KEY_ON_TABLET: &str = "on_tablet";
const KEY_SOUND: &str = "alert_sound";
const KEY_SOUND_DEVICE: &str = "sound_device";
const KEY_UPDATES: &str = "update_check";
const KEY_UPDATE_ASKED: &str = "update_asked";
const KEY_UPDATE_FOUND: &str = "update_found";

/// The settings of the player.
#[derive(Clone, PartialEq, Eq)]
pub struct Settings {
    /// Address of the game as entered.
    pub address: String,
    /// Passphrase as entered. Never print or log it.
    pub passphrase: String,
    /// Whether the window stays above all others.
    pub always_on_top: bool,
    /// Whether WingPad on the tablet may ask which panels the PC shows.
    pub shared: bool,
    /// The panels that the tablet shows while it is connected.
    pub on_tablet: Vec<Panel>,
    /// Whether alerts make a sound.
    pub sound: bool,
    /// Name of the device that plays them. Empty means the default device of Windows.
    pub sound_device: String,
    /// Whether the program asks GitHub for a newer version.
    pub updates: bool,
    /// When GitHub answered last, in seconds since 1970.
    pub update_asked: u64,
    /// The newer version from that answer. Empty means none.
    pub update_found: String,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            address: DEFAULT_ADDRESS.to_owned(),
            passphrase: String::new(),
            always_on_top: false,
            shared: false,
            on_tablet: Vec::new(),
            sound: true,
            sound_device: String::new(),
            updates: true,
            update_asked: 0,
            update_found: String::new(),
        }
    }
}

impl Settings {
    /// Reads the settings. A passphrase that this Windows account cannot decrypt counts as missing.
    pub fn load(storage: &dyn eframe::Storage) -> Self {
        Self {
            address: storage.get_string(KEY_ADDRESS).unwrap_or_else(|| DEFAULT_ADDRESS.to_owned()),
            passphrase: storage
                .get_string(KEY_SECRET)
                .and_then(|text| from_hex(&text))
                .and_then(|bytes| secret::unprotect(&bytes))
                .and_then(|bytes| String::from_utf8(bytes).ok())
                .unwrap_or_default(),
            always_on_top: storage.get_string(KEY_ON_TOP).as_deref() == Some("true"),
            shared: storage.get_string(KEY_SHARED).as_deref() == Some("true"),
            on_tablet: layout::split(&storage.get_string(KEY_ON_TABLET).unwrap_or_default()),
            sound: storage.get_string(KEY_SOUND).as_deref() != Some("false"),
            sound_device: storage.get_string(KEY_SOUND_DEVICE).unwrap_or_default(),
            updates: storage.get_string(KEY_UPDATES).as_deref() != Some("false"),
            update_asked: storage.get_string(KEY_UPDATE_ASKED).and_then(|text| text.parse().ok()).unwrap_or(0),
            update_found: storage.get_string(KEY_UPDATE_FOUND).unwrap_or_default(),
        }
    }

    /// Writes the settings. The passphrase is only written if the system can encrypt it.
    pub fn save(&self, storage: &mut dyn eframe::Storage) {
        storage.set_string(KEY_ADDRESS, self.address.clone());
        storage.set_string(KEY_ON_TOP, self.always_on_top.to_string());
        storage.set_string(KEY_SHARED, self.shared.to_string());
        storage.set_string(KEY_ON_TABLET, layout::join(self.on_tablet.iter().copied()));
        storage.set_string(KEY_SOUND, self.sound.to_string());
        storage.set_string(KEY_SOUND_DEVICE, self.sound_device.clone());
        storage.set_string(KEY_UPDATES, self.updates.to_string());
        storage.set_string(KEY_UPDATE_ASKED, self.update_asked.to_string());
        storage.set_string(KEY_UPDATE_FOUND, self.update_found.clone());
        let protected = if self.passphrase.is_empty() { None } else { secret::protect(self.passphrase.as_bytes()) };
        match protected {
            Some(bytes) => storage.set_string(KEY_SECRET, to_hex(&bytes)),
            None => storage.remove_string(KEY_SECRET),
        }
    }

    /// Checks the input and returns what the client needs, or the reason in German.
    pub fn checked(&self) -> Result<(String, Passphrase), &'static str> {
        let address = parse_address(&self.address)?;
        match Passphrase::parse(&self.passphrase) {
            Ok(Some(passphrase)) => Ok((address, passphrase)),
            Ok(None) => Err("Die Passphrase fehlt."),
            Err(PassphraseError::TooLong) => Err("Die Passphrase ist zu lang."),
            Err(PassphraseError::NotPrintableAscii) => {
                Err("Die Passphrase enthält Zeichen, die das Spiel nicht annimmt.")
            }
        }
    }
}

/// Checks an address. Public addresses are refused, because the game does not encrypt the
/// connection and the passphrase must never cross the internet in the clear.
fn parse_address(input: &str) -> Result<String, &'static str> {
    const INVALID: &str = "Die Adresse ist ungültig. Beispiel: 127.0.0.1:2942";
    let text = input.trim();
    let (host, port) = match text.parse::<IpAddr>() {
        Ok(ip) => (ip, DEFAULT_PORT),
        Err(_) => match text.parse::<std::net::SocketAddr>() {
            Ok(address) => (address.ip(), address.port()),
            Err(_) => {
                let port = match text.strip_prefix("localhost") {
                    Some("") => DEFAULT_PORT,
                    Some(rest) => rest.strip_prefix(':').and_then(|port| port.parse().ok()).ok_or(INVALID)?,
                    None => return Err(INVALID),
                };
                (IpAddr::from([127, 0, 0, 1]), port)
            }
        },
    };
    if !is_local(host) {
        return Err("Nur Adressen im eigenen Netz sind erlaubt, weil das Spiel unverschlüsselt sendet.");
    }
    if port < 1024 {
        return Err(INVALID);
    }
    Ok(std::net::SocketAddr::new(host, port).to_string())
}

/// Whether an address belongs to this computer or the own network.
pub(crate) fn is_local(address: IpAddr) -> bool {
    match address {
        IpAddr::V4(ip) => ip.is_loopback() || ip.is_private() || ip.is_link_local(),
        IpAddr::V6(ip) => ip.is_loopback() || ip.is_unique_local() || ip.is_unicast_link_local(),
    }
}

pub(crate) fn to_hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

pub(crate) fn from_hex(text: &str) -> Option<Vec<u8>> {
    if !text.is_ascii() || !text.len().is_multiple_of(2) {
        return None;
    }
    (0..text.len()).step_by(2).map(|at| u8::from_str_radix(&text[at..at + 2], 16).ok()).collect()
}

/// Encryption with the key of the Windows account (DPAPI).
#[cfg(windows)]
mod secret {
    use std::ptr::{null, null_mut};

    use windows_sys::Win32::{
        Foundation::LocalFree,
        Security::Cryptography::{CRYPT_INTEGER_BLOB, CRYPTPROTECT_UI_FORBIDDEN, CryptProtectData, CryptUnprotectData},
    };

    pub fn protect(plain: &[u8]) -> Option<Vec<u8>> {
        convert(plain, |input, output| {
            // SAFETY: both blobs are valid for the call, and all optional pointers may be null.
            unsafe { CryptProtectData(input, null(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, output) }
        })
    }

    pub fn unprotect(protected: &[u8]) -> Option<Vec<u8>> {
        convert(protected, |input, output| {
            // SAFETY: both blobs are valid for the call, and all optional pointers may be null.
            unsafe { CryptUnprotectData(input, null_mut(), null(), null(), null(), CRYPTPROTECT_UI_FORBIDDEN, output) }
        })
    }

    fn convert(
        bytes: &[u8],
        call: impl FnOnce(*const CRYPT_INTEGER_BLOB, *mut CRYPT_INTEGER_BLOB) -> i32,
    ) -> Option<Vec<u8>> {
        let input = CRYPT_INTEGER_BLOB { cbData: u32::try_from(bytes.len()).ok()?, pbData: bytes.as_ptr().cast_mut() };
        let mut output = CRYPT_INTEGER_BLOB { cbData: 0, pbData: null_mut() };
        if call(&raw const input, &raw mut output) == 0 || output.pbData.is_null() {
            return None;
        }
        // SAFETY: on success Windows returns a buffer of `cbData` bytes that the caller frees once.
        unsafe {
            let result = std::slice::from_raw_parts(output.pbData, output.cbData as usize).to_vec();
            LocalFree(output.pbData.cast());
            Some(result)
        }
    }
}

/// Without a system key store nothing is kept: the player enters the passphrase at each start.
#[cfg(not(windows))]
mod secret {
    pub fn protect(_plain: &[u8]) -> Option<Vec<u8>> {
        None
    }

    pub fn unprotect(_protected: &[u8]) -> Option<Vec<u8>> {
        None
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use super::*;

    #[derive(Default)]
    struct Memory(HashMap<String, String>);

    impl eframe::Storage for Memory {
        fn get_string(&self, key: &str) -> Option<String> {
            self.0.get(key).cloned()
        }
        fn set_string(&mut self, key: &str, value: String) {
            self.0.insert(key.to_owned(), value);
        }
        fn remove_string(&mut self, key: &str) {
            self.0.remove(key);
        }
        fn flush(&mut self) {}
    }

    #[test]
    fn addresses_in_the_own_network_are_accepted() {
        assert_eq!(parse_address(" 127.0.0.1 "), Ok("127.0.0.1:2942".to_owned()));
        assert_eq!(parse_address("localhost"), Ok("127.0.0.1:2942".to_owned()));
        assert_eq!(parse_address("localhost:3000"), Ok("127.0.0.1:3000".to_owned()));
        assert_eq!(parse_address("192.168.1.20:2942"), Ok("192.168.1.20:2942".to_owned()));
        assert_eq!(parse_address("::1"), Ok("[::1]:2942".to_owned()));
    }

    #[test]
    fn public_and_broken_addresses_are_refused() {
        for text in ["8.8.8.8", "2001:4860:4860::8888", "", "localhosts", "127.0.0.1:80", "127.0.0.1:99999", "http://x"]
        {
            assert!(parse_address(text).is_err(), "{text}");
        }
    }

    #[test]
    fn the_passphrase_is_never_stored_in_clear_text() {
        let settings = Settings {
            passphrase: "secret-words".to_owned(),
            always_on_top: true,
            shared: true,
            on_tablet: vec![Panel::Warnings, Panel::Tech],
            sound: false,
            sound_device: "Kopfhörer".to_owned(),
            ..Default::default()
        };
        let mut memory = Memory::default();
        settings.save(&mut memory);
        let hex = to_hex(b"secret-words");
        assert!(memory.0.values().all(|value| !value.contains("secret-words") && !value.contains(&hex)));
        let loaded = Settings::load(&memory);
        assert!(loaded.always_on_top && loaded.shared);
        assert_eq!(loaded.on_tablet, settings.on_tablet);
        assert!(!loaded.sound && Settings::load(&Memory::default()).sound);
        assert_eq!(loaded.sound_device, "Kopfhörer");
        // Only Windows offers the key store.
        assert_eq!(loaded.passphrase, if cfg!(windows) { "secret-words" } else { "" });
    }

    #[test]
    fn damaged_storage_is_survived() {
        let mut memory = Memory::default();
        memory.0.insert(KEY_SECRET.to_owned(), "zz\u{e4}".to_owned());
        assert_eq!(Settings::load(&memory).passphrase, "");
    }

    #[test]
    fn a_missing_passphrase_is_reported() {
        assert!(Settings::default().checked().is_err());
    }
}
