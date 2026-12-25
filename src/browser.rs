//! YouTube links clicked in other programs open here. On Linux Iruka takes the place of the
//! default browser for web links, keeps the ones it can show and hands all others on to the
//! browser that was there before. Inside a browser only a userscript can do that.
use std::io::{Read, Write};
use std::net::TcpListener;
use std::time::{Duration, Instant};

/// Whether this is a page of YouTube that Iruka shows itself.
pub fn opens_here(url: &str) -> bool {
    let url = url.trim();
    let Some((scheme, rest)) = url.split_once("://") else { return false };
    if !matches!(scheme.to_ascii_lowercase().as_str(), "http" | "https") {
        return false;
    }
    let (host, path) = rest.split_at(rest.find(['/', '?', '#']).unwrap_or(rest.len()));
    let host = host.to_ascii_lowercase();
    let host = host.strip_prefix("www.").or_else(|| host.strip_prefix("m.")).unwrap_or(&host);
    let page = path.trim_start_matches('/').split(['/', '?', '#']).next().unwrap_or_default();
    match host {
        "youtu.be" => crate::api::innertube::parse_youtube_url(url).is_some(),
        "youtube.com" => {
            matches!(page, "watch" | "shorts" | "live" | "playlist" | "channel") && crate::api::innertube::parse_youtube_url(url).is_some()
                || page == "results" && path.contains("search_query=")
        }
        _ => false,
    }
}

/// Opens a web page in the browser, never here.
pub fn open(url: &str) {
    let url = url.trim();
    if !crate::ui::is_web_url(url) {
        return;
    }
    #[cfg(target_os = "linux")]
    if desktop::taken() {
        // never through the system here: it would hand the link straight back, for ever
        if !desktop::launch(&desktop::browser(), url) {
            eprintln!("iruka: no browser could be started");
        }
        return;
    }
    let _ = open::that_detached(url);
}

#[cfg(target_os = "linux")]
pub use desktop::{refresh, take, taken};

#[cfg(target_os = "linux")]
mod desktop {
    use std::path::PathBuf;
    use std::process::{Command, Stdio};

    const ENTRY: &str = "iruka-links.desktop";
    const SCHEMES: [&str; 2] = ["x-scheme-handler/http", "x-scheme-handler/https"];

    fn home(variable: &str, usual: &str) -> PathBuf {
        std::env::var_os(variable)
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| PathBuf::from(std::env::var_os("HOME").unwrap_or_default()).join(usual))
    }

    fn own_entry() -> PathBuf {
        home("XDG_DATA_HOME", ".local/share").join("applications").join(ENTRY)
    }

    /// The browser that had the links before is written down here.
    fn note() -> PathBuf {
        crate::store::data_dir().join("browser")
    }

    fn folders() -> Vec<PathBuf> {
        let system = std::env::var("XDG_DATA_DIRS").ok().filter(|d| !d.is_empty()).unwrap_or_else(|| "/usr/local/share:/usr/share".into());
        std::iter::once(home("XDG_DATA_HOME", ".local/share")).chain(system.split(':').map(PathBuf::from)).map(|d| d.join("applications")).collect()
    }

    /// The first value of `key` in `section` of a desktop file.
    pub(super) fn value<'a>(text: &'a str, section: &str, key: &str) -> Option<&'a str> {
        let mut inside = false;
        text.lines().map(str::trim).find_map(|line| {
            if line.starts_with('[') {
                inside = line.trim_matches(['[', ']']) == section;
                return None;
            }
            let (k, v) = line.split_once('=')?;
            (inside && k.trim() == key).then(|| v.trim())
        })
    }

    /// Whether web links come to Iruka first.
    pub fn taken() -> bool {
        let list = std::fs::read_to_string(home("XDG_CONFIG_HOME", ".config").join("mimeapps.list")).unwrap_or_default();
        value(&list, "Default Applications", SCHEMES[1]).is_some_and(|v| v.split(';').next() == Some(ENTRY))
    }

    /// The browser other links go to: the one there was, or any there is.
    pub fn browser() -> String {
        let known = std::fs::read_to_string(note()).unwrap_or_default().trim().to_string();
        let there = |id: &str| folders().iter().any(|d| d.join(id).is_file());
        if !known.is_empty() && there(&known) {
            return known;
        }
        for folder in folders() {
            for file in std::fs::read_dir(folder).into_iter().flatten().flatten() {
                let name = file.file_name().to_string_lossy().into_owned();
                let text = std::fs::read_to_string(file.path()).unwrap_or_default();
                if name != ENTRY && value(&text, "Desktop Entry", "MimeType").is_some_and(|m| m.split(';').any(|m| m == SCHEMES[1])) {
                    return name;
                }
            }
        }
        String::new()
    }

    /// The words of an Exec line, with the link in its place.
    pub(super) fn words(exec: &str, url: &str) -> Vec<String> {
        let (mut words, mut word, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
        let mut chars = exec.chars();
        while let Some(c) = chars.next() {
            match c {
                '"' => (quoted, any) = (!quoted, true),
                '\\' if quoted => word.extend(chars.next()),
                ' ' | '\t' if !quoted => {
                    if any || !word.is_empty() {
                        words.push(std::mem::take(&mut word));
                    }
                    any = false;
                }
                c => word.push(c),
            }
        }
        if any || !word.is_empty() {
            words.push(word);
        }
        let mut placed = false;
        let mut words: Vec<String> = words
            .into_iter()
            .filter_map(|w| match w.as_str() {
                "%u" | "%U" | "%f" | "%F" => {
                    placed = true;
                    Some(url.to_string())
                }
                "%i" | "%c" | "%k" => None,
                _ => Some(w.replace("%%", "%")),
            })
            .collect();
        if !placed {
            words.push(url.to_string());
        }
        words
    }

    pub fn launch(id: &str, url: &str) -> bool {
        if id.is_empty() {
            return false;
        }
        let Some(text) = folders().iter().find_map(|d| std::fs::read_to_string(d.join(id)).ok()) else { return false };
        let Some(exec) = value(&text, "Desktop Entry", "Exec") else { return false };
        let words = words(exec, url);
        let started = Command::new(&words[0]).args(&words[1..]).stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).spawn();
        match started {
            Ok(mut child) => {
                std::thread::spawn(move || child.wait());
                true
            }
            Err(_) => false,
        }
    }

    /// A path as one word of an Exec line. xdg-open does not understand quotes, so only where they are needed.
    pub(super) fn word(path: &str) -> String {
        let path = path.replace('%', "%%");
        if path.chars().all(|c| c.is_alphanumeric() || "/._-+%@:,=".contains(c)) {
            return path;
        }
        let path = path.replace('\\', "\\\\").replace('"', "\\\"").replace('`', "\\`").replace('$', "\\$");
        format!("\"{path}\"")
    }

    fn entry() -> Option<String> {
        // an AppImage runs from a place that is gone when it ends
        let program = std::env::var("APPIMAGE").ok().or_else(|| Some(std::env::current_exe().ok()?.to_string_lossy().into_owned()))?;
        // replaced by a new version while running
        let program = program.trim_end_matches(" (deleted)");
        let program_word = word(program);
        Some(format!(
            "[Desktop Entry]\nType=Application\nName=Iruka (YouTube links)\nNoDisplay=true\nTryExec={program}\nExec={program_word} --link %u\nIcon=iruka\nTerminal=false\nMimeType={};{};\n",
            SCHEMES[0], SCHEMES[1],
        ))
    }

    /// The entry follows the program when that moves. Without it no link would open.
    pub fn refresh() {
        if let Some(entry) = entry().filter(|_| taken()) {
            if std::fs::read_to_string(own_entry()).ok().as_ref() != Some(&entry) {
                let _ = std::fs::write(own_entry(), entry);
            }
        }
    }

    fn give_to(id: &str) -> anyhow::Result<()> {
        let done = Command::new("xdg-mime").arg("default").arg(id).args(SCHEMES).stdin(Stdio::null()).output()?;
        anyhow::ensure!(done.status.success(), "xdg-mime: {}", String::from_utf8_lossy(&done.stderr).trim());
        Ok(())
    }

    /// Takes web links over, or gives them back. Runs programs: not for the window's thread.
    pub fn take(on: bool) -> anyhow::Result<()> {
        if on == taken() {
            return Ok(());
        }
        if !on {
            let browser = browser();
            anyhow::ensure!(!browser.is_empty(), "no browser found");
            give_to(&browser)?;
            anyhow::ensure!(!taken(), "the system kept its setting");
            let _ = std::fs::remove_file(own_entry());
            return Ok(());
        }
        let now = Command::new("xdg-mime").args(["query", "default", SCHEMES[1]]).stdin(Stdio::null()).output()?;
        let now = String::from_utf8_lossy(&now.stdout).trim().to_string();
        if !now.is_empty() && now != ENTRY {
            std::fs::write(note(), now)?;
        }
        anyhow::ensure!(!browser().is_empty(), "no browser found");
        let entry = entry().ok_or_else(|| anyhow::anyhow!("where is Iruka?"))?;
        std::fs::create_dir_all(own_entry().parent().unwrap_or(&PathBuf::new()))?;
        std::fs::write(own_entry(), entry)?;
        give_to(ENTRY)?;
        anyhow::ensure!(taken(), "the system kept its setting");
        Ok(())
    }
}

// ───────────────────────── inside the browser ─────────────────────────

pub const SCRIPT_MANAGER: &str = "https://violentmonkey.github.io/get-it/";
const SCRIPT: &str = include_str!("../userscript/iruka.user.js");

/// Shows the browser our userscript, which a script manager offers to install. It is only
/// served to this machine, and only for a few minutes.
pub fn offer_script() -> anyhow::Result<()> {
    let server = TcpListener::bind(("127.0.0.1", 0))?;
    server.set_nonblocking(true)?;
    let address = format!("http://127.0.0.1:{}/iruka.user.js", server.local_addr()?.port());
    std::thread::spawn(move || {
        let start = Instant::now();
        while start.elapsed() < Duration::from_secs(300) {
            let Ok((mut stream, _)) = server.accept() else {
                std::thread::sleep(Duration::from_millis(100));
                continue;
            };
            let _ = stream.set_nonblocking(false);
            let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
            let mut request = [0u8; 2048];
            let read = stream.read(&mut request).unwrap_or(0);
            let known = request[..read].starts_with(b"GET /iruka.user.js");
            let (status, body) = if known { ("200 OK", SCRIPT) } else { ("404 Not Found", "") };
            let _ = write!(
                stream,
                "HTTP/1.1 {status}\r\nContent-Type: text/javascript; charset=utf-8\r\nContent-Length: {}\r\nCache-Control: no-store\r\nConnection: close\r\n\r\n{body}",
                body.len()
            );
        }
    });
    open(&address);
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_pages_iruka_can_show_open_here() {
        for url in [
            "https://www.youtube.com/watch?v=dQw4w9WgXcQ&t=42",
            "https://youtu.be/dQw4w9WgXcQ?si=abc",
            "http://m.youtube.com/shorts/dQw4w9WgXcQ",
            "https://YouTube.com/playlist?list=PLabcdefghij",
            "https://www.youtube.com/results?search_query=whale",
        ] {
            assert!(opens_here(url), "{url}");
        }
        for url in [
            "https://www.youtube.com/",
            "https://studio.youtube.com/watch?v=dQw4w9WgXcQ",
            "https://www.youtube.com/redirect?q=https%3A%2F%2Fa.b&v=dQw4w9WgXcQ",
            "https://youtube.com.evil.example/watch?v=dQw4w9WgXcQ",
            "https://evil.example/youtube.com/watch?v=dQw4w9WgXcQ",
            "https://accounts.google.com/?continue=https://www.youtube.com/watch?v=dQw4w9WgXcQ",
            "file:///youtu.be/dQw4w9WgXcQ",
            "--help",
        ] {
            assert!(!opens_here(url), "{url}");
        }
    }

    #[cfg(target_os = "linux")]
    #[test]
    fn the_browser_gets_the_link_in_its_place() {
        use super::desktop::{value, word, words};
        assert_eq!(words("/usr/lib/floorp/floorp %u", "https://a.b/?c d"), ["/usr/lib/floorp/floorp", "https://a.b/?c d"]);
        assert_eq!(words(r#""/opt/my browser/run" --name "a \"b\"" %U --new"#, "u"), ["/opt/my browser/run", "--name", "a \"b\"", "u", "--new"]);
        assert_eq!(words("firefox", "u"), ["firefox", "u"]);
        assert_eq!(word("/home/a/.local/opt/iruka/iruka"), "/home/a/.local/opt/iruka/iruka");
        assert_eq!(words(&word("/home/a b/50% $x"), "u"), ["/home/a b/50% $x", "u"]);
        let file = "[Desktop Action x]\nExec=no\n[Desktop Entry]\nExec=yes %u\n";
        assert_eq!(value(file, "Desktop Entry", "Exec"), Some("yes %u"));
    }
}
