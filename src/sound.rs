//! The alert sounds: how they are made, when they ring and where they are played.

use crate::alerts::{ActiveAlerts, Alert};

/// Samples per second.
const SAMPLE_RATE: u32 = 22_050;
/// The missile warning starts again after this time.
const REPEAT_SECONDS: f64 = 0.9;

/// Where sounds can be played. Tests listen here instead of making noise.
pub trait Output {
    /// The names of the connected devices.
    fn devices(&self) -> Vec<String>;
    /// Plays the sound of `alert` without waiting for its end. An empty `device` is the default
    /// device of the system. A device that is not connected plays nothing.
    fn play(&self, device: &str, alert: Alert);
}

/// Decides when a sound starts: the missile warning over and over, any other alert once when it
/// begins. The missile warning keeps the others quiet.
#[derive(Debug, Default)]
pub struct Bell {
    before: ActiveAlerts,
    missile_at: Option<f64>,
}

impl Bell {
    /// The sound to start at `now`, in seconds.
    pub fn update(&mut self, active: ActiveAlerts, now: f64) -> Option<Alert> {
        let before = std::mem::replace(&mut self.before, active);
        if active[Alert::Missile as usize] {
            if self.missile_at.is_some_and(|at| now - at < REPEAT_SECONDS) {
                return None;
            }
            self.missile_at = Some(now);
            return Some(Alert::Missile);
        }
        self.missile_at = None;
        Alert::ALL.into_iter().find(|alert| active[*alert as usize] && !before[*alert as usize])
    }
}

/// Pitch in hertz and length in milliseconds of each note; pitch 0 is a pause. Same as in WingPad.
fn notes(alert: Alert) -> &'static [(u32, u32)] {
    match alert {
        Alert::Missile => &[(1_480, 90), (0, 40), (1_480, 90), (0, 40), (1_480, 90)],
        Alert::Hit => &[(330, 110), (220, 180)],
        Alert::Downed => &[(440, 200), (0, 60), (330, 200), (0, 60), (247, 300)],
        Alert::ShieldsLow => &[(880, 140), (0, 50), (660, 140), (0, 50), (520, 220)],
        Alert::FuelLow => &[(392, 130), (0, 90), (392, 130)],
        Alert::Arrival => &[(523, 120), (659, 120), (784, 260)],
    }
}

/// Mono samples of 16 bits, computed so that no recording is needed.
#[cfg_attr(not(any(windows, test)), expect(dead_code, reason = "only Windows plays sounds"))]
fn samples(alert: Alert) -> Vec<i16> {
    let fade = f64::from(SAMPLE_RATE / 200);
    let mut samples = Vec::new();
    for (pitch, ms) in notes(alert) {
        let length = SAMPLE_RATE * ms / 1_000;
        samples.extend((0..length).map(|index| {
            // Soft edges, since a hard start or end clicks. The third harmonic cuts through game sound.
            let edge = (f64::from(index.min(length - 1 - index)) / fade).min(1.0);
            let angle = std::f64::consts::TAU * f64::from(*pitch) * f64::from(index) / f64::from(SAMPLE_RATE);
            ((angle.sin() + (3.0 * angle).sin() / 3.0) * 0.7 * edge * f64::from(i16::MAX)) as i16
        }));
    }
    samples
}

/// The sound devices of this computer.
pub struct Speakers;

/// Only Windows plays sounds.
#[cfg(not(windows))]
impl Output for Speakers {
    fn devices(&self) -> Vec<String> {
        Vec::new()
    }

    fn play(&self, _device: &str, _alert: Alert) {}
}

#[cfg(windows)]
impl Output for Speakers {
    fn devices(&self) -> Vec<String> {
        wave::devices()
    }

    fn play(&self, device: &str, alert: Alert) {
        let device = device.to_owned();
        // Opening a device can take a while, above all with Bluetooth. Without a thread the display
        // still works, so a failure is ignored.
        let _ = std::thread::Builder::new().name("sound".to_owned()).spawn(move || {
            if let Some(id) = wave::find(&device) {
                wave::play(id, &samples(alert));
            }
        });
    }
}

/// Sound output of Windows (waveOut), which converts to the format of the device by itself.
#[cfg(windows)]
mod wave {
    use std::{
        ptr::null_mut,
        time::{Duration, Instant},
    };

    use windows_sys::Win32::Media::Audio::{
        CALLBACK_NULL, WAVE_FORMAT_PCM, WAVE_MAPPER, WAVEFORMATEX, WAVEHDR, WAVEOUTCAPSW, WHDR_DONE, waveOutClose,
        waveOutGetDevCapsW, waveOutGetNumDevs, waveOutOpen, waveOutPrepareHeader, waveOutReset, waveOutUnprepareHeader,
        waveOutWrite,
    };

    use super::SAMPLE_RATE;

    /// What a device may take longer than the sound itself.
    const PATIENCE: Duration = Duration::from_secs(2);

    /// shortcut: Windows cuts these names after 31 characters, and two devices with the same name
    /// cannot be told apart. Use the MMDevice interface if that ever happens.
    pub fn devices() -> Vec<String> {
        // SAFETY: the function takes nothing and only counts.
        let count = unsafe { waveOutGetNumDevs() };
        (0..count).map(|id| name(id).unwrap_or_default()).collect()
    }

    pub fn find(device: &str) -> Option<u32> {
        if device.is_empty() {
            return Some(WAVE_MAPPER);
        }
        devices().iter().position(|name| name == device).and_then(|id| u32::try_from(id).ok())
    }

    fn name(id: u32) -> Option<String> {
        let mut caps = WAVEOUTCAPSW::default();
        // SAFETY: `caps` is valid for the call and its size is passed along.
        if unsafe { waveOutGetDevCapsW(id as usize, &raw mut caps, size_of::<WAVEOUTCAPSW>() as u32) } != 0 {
            return None;
        }
        // The struct is packed, so the name is copied out before it is used.
        let name = caps.szPname;
        let end = name.iter().position(|unit| *unit == 0).unwrap_or(name.len());
        let text = String::from_utf16_lossy(&name[..end]);
        // Show that a name was cut.
        Some(if end == name.len() - 1 { format!("{}…", text.trim_end()) } else { text })
    }

    /// Plays and returns at the end. A device that refuses plays nothing.
    pub fn play(id: u32, samples: &[i16]) {
        const HEADER: u32 = size_of::<WAVEHDR>() as u32;
        const WIDTH: u16 = size_of::<i16>() as u16;
        let format = WAVEFORMATEX {
            wFormatTag: WAVE_FORMAT_PCM as u16,
            nChannels: 1,
            nSamplesPerSec: SAMPLE_RATE,
            nAvgBytesPerSec: SAMPLE_RATE * u32::from(WIDTH),
            nBlockAlign: WIDTH,
            wBitsPerSample: WIDTH * 8,
            cbSize: 0,
        };
        let mut device = null_mut();
        // SAFETY: `format` and `device` are valid for the call. No callback is used.
        if unsafe { waveOutOpen(&raw mut device, id, &raw const format, 0, 0, CALLBACK_NULL) } != 0 {
            return;
        }
        let mut header = WAVEHDR {
            lpData: samples.as_ptr().cast_mut().cast(),
            dwBufferLength: size_of_val(samples) as u32,
            ..Default::default()
        };
        let header = &raw mut header;
        let length = Duration::from_secs_f64(samples.len() as f64 / f64::from(SAMPLE_RATE));
        // SAFETY: `header` and `samples` outlive the playback: `waveOutReset` ends it before they
        // are released. Windows only reads the samples. It sets the flags from another thread,
        // therefore the volatile read.
        unsafe {
            if waveOutPrepareHeader(device, header, HEADER) == 0 {
                if waveOutWrite(device, header, HEADER) == 0 {
                    let end = Instant::now() + length + PATIENCE;
                    while (&raw const (*header).dwFlags).read_volatile() & WHDR_DONE == 0 && Instant::now() < end {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                }
                waveOutReset(device);
                waveOutUnprepareHeader(device, header, HEADER);
            }
            waveOutClose(device);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn active(alerts: &[Alert]) -> ActiveAlerts {
        Alert::ALL.map(|alert| alerts.contains(&alert))
    }

    #[test]
    fn an_alert_rings_once_when_it_begins() {
        let mut bell = Bell::default();
        assert_eq!(bell.update(active(&[]), 0.0), None);
        assert_eq!(bell.update(active(&[Alert::ShieldsLow]), 1.0), Some(Alert::ShieldsLow));
        assert_eq!(bell.update(active(&[Alert::ShieldsLow]), 9.0), None);
        assert_eq!(bell.update(active(&[Alert::Hit, Alert::ShieldsLow]), 10.0), Some(Alert::Hit));
        // The shields were low all the time, so the end of the hit starts nothing.
        assert_eq!(bell.update(active(&[Alert::ShieldsLow]), 12.0), None);
        assert_eq!(bell.update(active(&[]), 13.0), None);
        assert_eq!(bell.update(active(&[Alert::ShieldsLow]), 14.0), Some(Alert::ShieldsLow));
    }

    #[test]
    fn the_missile_rings_again_and_again_and_silences_the_rest() {
        let mut bell = Bell::default();
        let both = active(&[Alert::Missile, Alert::Hit]);
        assert_eq!(bell.update(both, 0.0), Some(Alert::Missile));
        assert_eq!(bell.update(both, 0.5), None);
        assert_eq!(bell.update(both, 0.95), Some(Alert::Missile));
        assert_eq!(bell.update(active(&[Alert::Hit]), 1.0), None);
        assert_eq!(bell.update(both, 1.1), Some(Alert::Missile));
    }

    #[test]
    fn sounds_are_short_and_start_and_end_silently() {
        for alert in Alert::ALL {
            let samples = samples(alert);
            assert!((1..=SAMPLE_RATE as usize * 9 / 10).contains(&samples.len()), "{alert:?}");
            assert_eq!((samples[0], samples[samples.len() - 1]), (0, 0), "{alert:?}");
            assert!(samples.iter().any(|sample| *sample > 10_000), "{alert:?}");
        }
    }

    #[cfg(windows)]
    #[test]
    fn a_missing_device_is_not_replaced_by_another() {
        assert_eq!(wave::find("No such device"), None);
        assert!(wave::find("").is_some());
    }
}
