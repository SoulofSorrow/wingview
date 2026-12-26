//! Asks GitHub whether there is a newer version. Nothing is downloaded or replaced.

use std::process::Command;

/// Leads to the newest release, for the question and for the browser.
const LATEST: &str = "https://github.com/SoulofSorrow/wingview/releases/latest";
/// Seconds between two questions.
const PAUSE: u64 = 24 * 60 * 60;

/// Whether enough time has passed since the last answer. Both are seconds since 1970.
pub fn is_due(asked: u64, now: u64) -> bool {
    // A time in the future comes from a clock that was wrong.
    now.checked_sub(asked).is_none_or(|age| age >= PAUSE)
}

/// Where GitHub sends a visitor who asks for the newest release. Waits for the answer.
///
/// Windows 10 and later bring curl along, which saves a TLS library in this program.
pub fn ask() -> Option<String> {
    let mut curl = Command::new(system("System32\\curl.exe", "curl"));
    curl.args(["--silent", "--head", "--proto", "=https", "--max-time", "10"]);
    curl.args(["--output", if cfg!(windows) { "NUL" } else { "/dev/null" }]);
    curl.args(["--write-out", "%{redirect_url}", LATEST]);
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(&mut curl, CREATE_NO_WINDOW);
    }
    let output = curl.output().ok().filter(|output| output.status.success())?;
    String::from_utf8(output.stdout).ok().filter(|address| !address.is_empty())
}

/// Opens the page of the newest release in the browser.
pub fn open_page() {
    // A failure has no place to be shown, and the player can try again.
    let _ = Command::new(system("explorer.exe", "xdg-open")).arg(LATEST).spawn();
}

/// The version at the end of the address, if it is newer than this program.
pub fn newer(address: &str) -> Option<String> {
    let found = address.rsplit_once("/tag/v")?.1;
    is_newer(found).then(|| found.to_owned())
}

/// Whether this version is newer than this program.
pub fn is_newer(version: &str) -> bool {
    parse(version) > parse(env!("CARGO_PKG_VERSION"))
}

fn parse(version: &str) -> Option<[u32; 3]> {
    let mut parts = version.split('.').map(|part| part.parse().ok());
    let version = [parts.next()??, parts.next()??, parts.next()??];
    parts.next().is_none().then_some(version)
}

/// The full path of a Windows program, so that no file next to this one can take its place.
fn system(windows: &str, other: &str) -> String {
    if cfg!(windows) {
        let root = std::env::var("SystemRoot").unwrap_or_else(|_| "C:\\Windows".to_owned());
        format!("{root}\\{windows}")
    } else {
        other.to_owned()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_a_higher_version_is_newer() {
        let [major, minor, patch] = parse(env!("CARGO_PKG_VERSION")).unwrap();
        assert!(is_newer(&format!("{major}.{minor}.{}", patch + 1)));
        assert!(is_newer(&format!("{major}.{}.0", minor + 10)));
        for text in [env!("CARGO_PKG_VERSION"), "0.0.9", "", "9", "9.9", "9.9.9.9", "9.9.9-beta", "9.9.x"] {
            assert!(!is_newer(text), "{text}");
        }
    }

    #[test]
    fn the_version_is_read_from_the_address() {
        let page = "https://github.com/SoulofSorrow/wingview/releases";
        assert_eq!(newer(&format!("{page}/tag/v999.1.2")).as_deref(), Some("999.1.2"));
        assert_eq!(newer(page), None);
        assert_eq!(newer(&format!("{page}/tag/nightly")), None);
    }

    #[test]
    fn it_asks_once_a_day() {
        assert!(is_due(0, 1_800_000_000));
        assert!(!is_due(1_800_000_000, 1_800_000_000 + PAUSE - 1));
        assert!(is_due(1_800_000_000, 1_800_000_000 + PAUSE));
        assert!(is_due(1_800_000_000, 1_700_000_000));
    }
}
