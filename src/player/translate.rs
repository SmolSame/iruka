//! Subtitles in a language the video has none in. YouTube turns away apps that ask for its
//! own translations (HTTP 429 for every video), so the lines of a track the video does have
//! go to Google Translate. Whole sentences are sent, not the pieces a track cuts them into.
use crate::api::{http, types::CaptionTrack};
use anyhow::{Context, Result, ensure};
use parking_lot::Mutex;
use serde_json::Value;
use std::collections::VecDeque;
use std::fmt::Write;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

/// A line on screen, in milliseconds.
#[derive(Clone, Debug, PartialEq)]
pub struct Line {
    pub start: u64,
    pub end: u64,
    pub text: String,
}

/// How much is asked for at once, and by how many requests at a time.
const ASK_LINES: usize = 60;
const ASK_CHARS: usize = 3000;
const AT_ONCE: usize = 3;

/// Written without spaces between words.
fn dense(c: char) -> bool {
    matches!(c as u32, 0x0E00..=0x0EFF | 0x1000..=0x109F | 0x1780..=0x17FF | 0x3000..=0x30FF | 0x3400..=0x9FFF | 0xFF00..=0xFFEF)
}

fn width(text: &str) -> usize {
    text.chars().map(|c| if dense(c) { 2 } else { 1 }).sum()
}

/// Puts pieces that make up one sentence together, as long as it stays readable on screen.
fn sentences(cues: Vec<Line>) -> Vec<Line> {
    let ends = |t: &str| t.trim_end_matches(['"', '”', '»', ')', '」', '』', '*']).ends_with(['.', '!', '?', '…', '。', '！', '？', '♪', '♫', ']', '）']);
    let speaker = |t: &str| t.starts_with(['-', '–', '♪', '♫', '[', '(', '（', '>']);
    let mut out: Vec<Line> = Vec::new();
    for cue in cues {
        if let Some(last) = out.last_mut() {
            let joined = last.end + 400 >= cue.start
                && !ends(&last.text)
                && !speaker(&cue.text)
                && width(&last.text) + width(&cue.text) <= 84
                && cue.end.saturating_sub(last.start) <= 7000;
            if joined {
                let tight = last.text.chars().last().is_some_and(dense) && cue.text.chars().next().is_some_and(dense);
                if !tight {
                    last.text.push(' ');
                }
                last.text.push_str(&cue.text);
                last.end = last.end.max(cue.end);
                continue;
            }
        }
        out.push(cue);
    }
    out
}

fn srt(lines: &[Line], translated: &[Option<String>]) -> String {
    let at = |ms: u64| format!("{:02}:{:02}:{:02},{:03}", ms / 3_600_000, ms / 60_000 % 60, ms / 1000 % 60, ms % 1000);
    let mut out = String::new();
    for (i, line) in lines.iter().enumerate() {
        let text = translated.get(i).and_then(|t| t.as_deref()).unwrap_or(&line.text);
        let _ = write!(out, "{}\n{} --> {}\n{}\n\n", i + 1, at(line.start), at(line.end.max(line.start + 1)), text);
    }
    out
}

/// The code Google Translate knows a language by.
fn code(lang: &str) -> &str {
    let lang = lang.strip_suffix("-orig").unwrap_or(lang);
    match lang {
        "zh-TW" | "zh-HK" | "zh-Hant" => "zh-TW",
        "zh" | "zh-CN" | "zh-SG" | "zh-Hans" => "zh-CN",
        "pt-PT" | "fr-CA" => lang,
        _ => lang.split('-').next().unwrap_or(lang),
    }
}

/// One translation per line, in the same order.
fn ask(from: &str, to: &str, lines: &[&str]) -> Result<Vec<String>> {
    let url = format!("https://translate.googleapis.com/translate_a/t?client=gtx&sl={}&tl={}&format=text", http::urlencode(code(from)), http::urlencode(code(to)));
    let form: Vec<(&str, &str)> = lines.iter().map(|l| ("q", *l)).collect();
    let answer = http::post_form(&url, &form)?;
    let out = answers(&answer);
    ensure!(out.len() == lines.len(), "{} answers to {} lines", out.len(), lines.len());
    Ok(out)
}

/// `["…"]`, or `[["…", "en"]]` where the language was to be found out.
fn answers(v: &Value) -> Vec<String> {
    let one = |v: &Value| v.as_str().or_else(|| v.get(0).and_then(Value::as_str)).map(str::to_string);
    v.as_array().into_iter().flatten().filter_map(one).collect()
}

/// Which lines go together in one request.
fn batches(lines: &[Line]) -> Vec<std::ops::Range<usize>> {
    let mut out = Vec::new();
    let (mut start, mut chars) = (0, 0);
    for (i, line) in lines.iter().enumerate() {
        let n = line.text.chars().count();
        if i > start && (i - start >= ASK_LINES || chars + n > ASK_CHARS) {
            out.push(start..i);
            (start, chars) = (i, 0);
        }
        chars += n;
    }
    if start < lines.len() {
        out.push(start..lines.len());
    }
    out
}

/// Tracks translated a moment ago, so turning subtitles off and on asks nobody again.
static DONE: Mutex<VecDeque<(String, Arc<str>)>> = Mutex::new(VecDeque::new());

pub fn key(video: &str, track: &CaptionTrack, to: &str) -> String {
    format!("{video} {} {} {to}", track.lang, track.auto)
}

pub fn done(key: &str) -> Option<Arc<str>> {
    DONE.lock().iter().find(|(k, _)| k == key).map(|(_, srt)| srt.clone())
}

/// Translates a track, beginning where the film is. `show` gets the lines as they are first,
/// again as soon as the part around there is ready, and again when more is.
pub fn translate(track: &CaptionTrack, key: &str, to: &str, at: f64, stop: &AtomicBool, mut show: impl FnMut(Arc<str>)) -> Result<()> {
    let cues = crate::downloads::spoken(track)?;
    let lines = sentences(cues.into_iter().map(|(start, end, text)| Line { start, end, text }).collect());
    let parts = batches(&lines);
    let here = (at.max(0.) * 1000.) as u64;
    let first = parts.iter().position(|r| lines[r.end - 1].end >= here).unwrap_or(0);
    let order: Vec<_> = parts[first..].iter().chain(&parts[..first]).cloned().collect();
    let mut translated: Vec<Option<String>> = vec![None; lines.len()];
    if !stop.load(Ordering::SeqCst) {
        show(srt(&lines, &translated).into());
    }
    let waves = order.chunks(AT_ONCE).count();
    for (n, wave) in order.chunks(AT_ONCE).enumerate() {
        if stop.load(Ordering::SeqCst) {
            return Ok(());
        }
        let answers: Vec<Result<Vec<String>>> = std::thread::scope(|s| {
            let asked: Vec<_> = wave
                .iter()
                .map(|r| {
                    let texts: Vec<&str> = lines[r.clone()].iter().map(|l| l.text.as_str()).collect();
                    s.spawn(move || {
                        ask(&track.lang, to, &texts).or_else(|_| {
                            std::thread::sleep(Duration::from_millis(1500));
                            ask(&track.lang, to, &texts)
                        })
                    })
                })
                .collect();
            asked.into_iter().map(|h| h.join().unwrap_or_else(|_| anyhow::bail!("translator stopped"))).collect()
        });
        for (range, answer) in wave.iter().zip(answers) {
            for (i, text) in range.clone().zip(answer.context("Google Translate did not answer")?) {
                translated[i] = Some(text);
            }
        }
        // a film of hours is shown to its end a few times over, not after every answer
        if n == 0 || n + 1 == waves || n % 8 == 0 {
            let out: Arc<str> = srt(&lines, &translated).into();
            if n + 1 == waves {
                let mut done = DONE.lock();
                done.retain(|(k, _)| k != key);
                done.push_back((key.to_string(), out.clone()));
                while done.len() > 6 {
                    done.pop_front();
                }
            }
            if !stop.load(Ordering::SeqCst) {
                show(out);
            }
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn line(start: u64, end: u64, text: &str) -> Line {
        Line { start, end, text: text.into() }
    }

    #[::core::prelude::v1::test]
    fn pieces_of_a_sentence_go_together() {
        let got = sentences(vec![
            line(0, 1000, "You know the rules"),
            line(1000, 2000, "and so do I."),
            line(2000, 3000, "A new one"),
            line(9000, 9900, "after a pause"),
            line(9900, 10500, "- Someone else"),
        ]);
        assert_eq!(got, [line(0, 2000, "You know the rules and so do I."), line(2000, 3000, "A new one"), line(9000, 9900, "after a pause"), line(9900, 10500, "- Someone else")]);
        // no space where the language has none, and never more than fits on the screen
        assert_eq!(sentences(vec![line(0, 900, "今日は"), line(900, 1800, "歌います")]), [line(0, 1800, "今日は歌います")]);
        let long = "word ".repeat(12);
        assert_eq!(sentences(vec![line(0, 900, long.trim()), line(900, 1800, long.trim())]).len(), 2);
    }

    #[::core::prelude::v1::test]
    fn every_line_is_asked_for_once() {
        let lines: Vec<Line> = (0..400).map(|i| line(i * 1000, i * 1000 + 900, &"x".repeat(40 + i as usize % 60))).collect();
        let parts = batches(&lines);
        assert_eq!((parts[0].start, parts.last().unwrap().end), (0, 400));
        assert!(parts.windows(2).all(|w| w[0].end == w[1].start));
        assert!(parts.iter().all(|r| r.len() <= ASK_LINES && lines[r.clone()].iter().map(|l| l.text.len()).sum::<usize>() <= ASK_CHARS));
        assert!(batches(&[]).is_empty());
    }

    #[::core::prelude::v1::test]
    fn both_shapes_of_an_answer_are_read() {
        assert_eq!(answers(&serde_json::json!(["a", "b"])), ["a", "b"]);
        assert_eq!(answers(&serde_json::json!([["a", "en"], ["b", "ja"]])), ["a", "b"]);
    }

    #[::core::prelude::v1::test]
    fn lines_without_a_translation_yet_keep_their_words() {
        let out = srt(&[line(1500, 2500, "one"), line(3_600_000, 3_601_000, "two")], &[Some("một".into()), None]);
        assert_eq!(out, "1\n00:00:01,500 --> 00:00:02,500\nmột\n\n2\n01:00:00,000 --> 01:00:01,000\ntwo\n\n");
    }

    #[::core::prelude::v1::test]
    fn languages_go_by_the_translators_names() {
        for (ours, theirs) in [("en-GB", "en"), ("es-419", "es"), ("zh-HK", "zh-TW"), ("zh-Hans", "zh-CN"), ("ja-orig", "ja"), ("pt-PT", "pt-PT"), ("vi", "vi")] {
            assert_eq!(code(ours), theirs);
        }
    }
}
