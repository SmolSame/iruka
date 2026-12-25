//! The app icon in the desktop's menus. The drawings are in assets/icon/, the packaged
//! sizes are made from them by `tools/icons.py`.

/// The icon's name in the menu entry. A desktop keeps the pictures it has shown for as
/// long as it runs, by name: a new drawing needs a new name to be seen at once.
#[cfg(target_os = "linux")]
const NAME: &str = "iruka-dolphin";

/// Puts the icon where the menu looks for it: the user's icon theme folder wins over the
/// system one, so a copy left there by an older version would hide the packaged icon.
pub fn install() {
    #[cfg(target_os = "linux")]
    std::thread::spawn(|| {
        let sizes: [(u32, &[u8]); 5] = [
            (32, include_bytes!("../../assets/icon/32.png")),
            (48, include_bytes!("../../assets/icon/48.png")),
            (64, include_bytes!("../../assets/icon/64.png")),
            (128, include_bytes!("../../assets/icon/128.png")),
            (256, include_bytes!("../../assets/logo.png")),
        ];
        let Some(theme) = dirs::data_dir().map(|d| d.join("icons/hicolor")) else { return };
        let mut changed = false;
        for (size, png) in sizes {
            let dir = theme.join(format!("{size}x{size}/apps"));
            // "iruka" is what menu entries made before asked for
            for name in [NAME, "iruka"] {
                let path = dir.join(format!("{name}.png"));
                if std::fs::read(&path).is_ok_and(|b| b == png) {
                    continue;
                }
                let _ = std::fs::create_dir_all(&dir);
                changed |= std::fs::write(&path, png).is_ok();
            }
        }
        if changed {
            // icon caches look at the folder's modification time
            let _ = std::process::Command::new("touch").arg(&theme).status();
            let _ = std::process::Command::new("gtk-update-icon-cache").args(["-q", "-t", "-f"]).arg(&theme).status();
        }
    });
}
