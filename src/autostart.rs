//! "Open at startup": Iruka among the programs the system starts when the user signs in.
//! The system's own list is the only place this is kept, so it can be changed there too.

/// Given to the program when the system starts it, not the user.
pub const FLAG: &str = "--background";

/// Whether the system starts Iruka.
pub fn on() -> bool {
    system::on()
}

pub fn set(on: bool) -> anyhow::Result<()> {
    system::set(on)
}

/// The system's list follows the program when that moves.
pub fn refresh() {
    // a test profile is not the user's Iruka
    if std::env::var_os("IRUKA_DATA_DIR").is_some_and(|d| !d.is_empty()) {
        return;
    }
    if on() {
        let _ = set(true);
    }
}

#[cfg(target_os = "linux")]
mod system {
    use std::path::PathBuf;

    fn file() -> PathBuf {
        crate::browser::home("XDG_CONFIG_HOME", ".config").join("autostart/iruka.desktop")
    }

    /// Desktops switch an entry off with a line instead of removing it.
    pub(super) fn active(entry: &str) -> bool {
        !entry.lines().map(|l| l.replace(' ', "").to_ascii_lowercase()).any(|l| l == "hidden=true" || l == "x-gnome-autostart-enabled=false")
    }

    pub fn on() -> bool {
        std::fs::read_to_string(file()).is_ok_and(|entry| active(&entry))
    }

    pub fn set(on: bool) -> anyhow::Result<()> {
        let file = file();
        if !on {
            return match std::fs::remove_file(file) {
                Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.into()),
                _ => Ok(()),
            };
        }
        let program = crate::browser::program().ok_or_else(|| anyhow::anyhow!("where is Iruka?"))?;
        let entry = format!(
            "[Desktop Entry]\nType=Application\nName=Iruka\nTryExec={program}\nExec={} {}\nIcon=iruka\nTerminal=false\n",
            crate::browser::word(&program),
            super::FLAG,
        );
        if std::fs::read_to_string(&file).ok().as_ref() == Some(&entry) {
            return Ok(());
        }
        if let Some(folder) = file.parent() {
            std::fs::create_dir_all(folder)?;
        }
        Ok(std::fs::write(file, entry)?)
    }
}

#[cfg(windows)]
mod system {
    use windows::Win32::Foundation::{ERROR_FILE_NOT_FOUND, ERROR_PATH_NOT_FOUND};
    use windows::Win32::System::Registry::*;
    use windows::core::{HSTRING, PCWSTR, w};

    const RUN: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
    /// Where Task Manager and the Settings app note what the user switched off.
    const APPROVED: PCWSTR = w!(r"Software\Microsoft\Windows\CurrentVersion\Explorer\StartupApproved\Run");
    const NAME: PCWSTR = w!("Iruka");

    fn read(key: PCWSTR, kind: REG_ROUTINE_FLAGS) -> Option<Vec<u8>> {
        let mut data = vec![0u8; 4096];
        let mut size = data.len() as u32;
        // SAFETY: the buffer and its size belong together and outlive the call
        let done = unsafe { RegGetValueW(HKEY_CURRENT_USER, key, NAME, kind, None, Some(data.as_mut_ptr().cast()), Some(&mut size)) };
        done.is_ok().then(|| {
            data.truncate(size as usize);
            data
        })
    }

    fn delete(key: PCWSTR) -> anyhow::Result<()> {
        // SAFETY: a plain call with constant strings
        let done = unsafe { RegDeleteKeyValueW(HKEY_CURRENT_USER, key, NAME) };
        if done == ERROR_FILE_NOT_FOUND || done == ERROR_PATH_NOT_FOUND {
            return Ok(());
        }
        Ok(done.ok()?)
    }

    pub fn on() -> bool {
        // an odd first byte means switched off
        read(RUN, RRF_RT_REG_SZ).is_some() && read(APPROVED, RRF_RT_REG_BINARY).is_none_or(|state| state.first().is_none_or(|b| b % 2 == 0))
    }

    pub fn set(on: bool) -> anyhow::Result<()> {
        if !on {
            return delete(RUN);
        }
        let command = HSTRING::from(format!("\"{}\" {}", std::env::current_exe()?.display(), super::FLAG));
        // the text and the 0 that ends it
        let size = (command.len() as u32 + 1) * 2;
        // SAFETY: an HSTRING is followed by a 0, which `size` counts
        unsafe { RegSetKeyValueW(HKEY_CURRENT_USER, RUN, NAME, REG_SZ.0, Some(command.as_ptr().cast()), size) }.ok()?;
        delete(APPROVED)
    }
}

#[cfg(not(any(windows, target_os = "linux")))]
mod system {
    pub fn on() -> bool {
        false
    }

    pub fn set(_: bool) -> anyhow::Result<()> {
        anyhow::bail!("not on this system")
    }
}

#[cfg(all(test, target_os = "linux"))]
mod tests {
    #[test]
    fn an_entry_switched_off_by_the_desktop_is_off() {
        use super::system::active;
        assert!(active("[Desktop Entry]\nExec=iruka --background\n"));
        assert!(!active("[Desktop Entry]\nHidden = true\n"));
        assert!(!active("[Desktop Entry]\nX-GNOME-Autostart-enabled=false\n"));
    }

    /// Run on its own: `XDG_CONFIG_HOME=/some/empty/folder`.
    #[test]
    #[ignore = "writes to the autostart folder in XDG_CONFIG_HOME"]
    fn switched_on_and_off() {
        assert!(std::env::var_os("XDG_CONFIG_HOME").is_some(), "use a folder of its own");
        assert!(!super::on());
        super::set(false).unwrap();
        super::set(true).unwrap();
        assert!(super::on());
        super::set(true).unwrap();
        super::set(false).unwrap();
        assert!(!super::on());
        super::set(true).unwrap();
    }
}
