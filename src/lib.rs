//! tersify: shrink noisy command output so an AI agent (or a human) can read it.
//!
//! The work is a pipeline of small steps. Each step is a plain function
//! that takes lines and gives back lines, and `shrink` chains them:
//!
//!   read lines -> clean each line -> squeeze blank lines -> collapse repeats -> print

use clap::Parser;
use std::error::Error;
use std::fs::File;
use std::io::{self, BufRead, BufReader, Write};

pub type MyResult<T> = Result<T, Box<dyn Error>>;

/// Shrink noisy command output (build logs, test runs, installs) for AI agents.
///
/// Example: flutter build ios 2>&1 | tersify --stats
#[derive(Debug, Parser)]
#[command(version, about)]
pub struct Args {
    /// Input file(s). Leave empty or use "-" to read from stdin
    #[arg(value_name = "FILE", default_value = "-")]
    pub files: Vec<String>,

    /// Keep colour codes instead of removing them
    #[arg(long)]
    pub keep_colors: bool,

    /// Print how much smaller the output got (to stderr, so it doesn't mix with the output)
    #[arg(short, long)]
    pub stats: bool,
}

pub fn run(args: Args) -> MyResult<()> {
    let mut input = Vec::new();
    for filename in &args.files {
        let reader = open(filename).map_err(|e| format!("{filename}: {e}"))?;
        input.extend(read_lines(reader)?);
    }

    let output = shrink(&input, args.keep_colors);

    let mut out = io::BufWriter::new(io::stdout().lock());
    for line in &output {
        writeln!(out, "{line}")?;
    }
    out.flush()?;

    if args.stats {
        eprintln!("{}", stats(&input, &output));
    }
    Ok(())
}

/// The whole pipeline in one place. Add new steps here.
pub fn shrink(lines: &[String], keep_colors: bool) -> Vec<String> {
    let cleaned: Vec<String> = lines
        .iter()
        .map(|line| clean_line(line, keep_colors))
        .collect();
    let squeezed = squeeze_blank(cleaned);
    collapse_repeats(squeezed)
    // TODO (see ROADMAP.md): collapse_similar, keep_errors, limit_lines
}

fn open(filename: &str) -> MyResult<Box<dyn BufRead>> {
    match filename {
        "-" => Ok(Box::new(BufReader::new(io::stdin()))),
        _ => Ok(Box::new(BufReader::new(File::open(filename)?))),
    }
}

/// Like `reader.lines()`, but doesn't crash on bytes that aren't valid UTF-8.
/// Build tools sometimes print those, and we still want to read the rest of the log.
fn read_lines(mut reader: impl BufRead) -> MyResult<Vec<String>> {
    let mut lines = Vec::new();
    let mut buf = Vec::new();
    while reader.read_until(b'\n', &mut buf)? > 0 {
        let text = String::from_utf8_lossy(&buf);
        lines.push(text.trim_end_matches(['\n', '\r']).to_string());
        buf.clear();
    }
    Ok(lines)
}

/// Step 1: clean up one line.
/// - A progress bar redraws itself on the same line with '\r', e.g. "10%\r20%\r30%".
///   Only the last drawing is what you'd see in the terminal, so keep that.
/// - Remove colour codes (unless the user asked to keep them).
/// - Remove spaces at the end of the line.
pub fn clean_line(line: &str, keep_colors: bool) -> String {
    let last_drawing = line.rsplit('\r').next().unwrap_or(line);
    let text = if keep_colors {
        last_drawing.to_string()
    } else {
        strip_ansi(last_drawing)
    };
    text.trim_end().to_string()
}

/// Remove ANSI escape codes: the invisible characters terminals use for
/// colours ("\x1b[31m" = red), clearing lines ("\x1b[K") and clickable links.
/// An AI agent doesn't need them, and they cost tokens.
pub fn strip_ansi(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    let mut chars = line.chars();

    while let Some(c) = chars.next() {
        if c != '\x1b' {
            out.push(c);
            continue;
        }
        match chars.next() {
            // "ESC [ ... m": skip until the final letter (any char from '@' to '~')
            Some('[') => {
                for c in chars.by_ref() {
                    if ('@'..='~').contains(&c) {
                        break;
                    }
                }
            }
            // "ESC ] ... BEL" or "ESC ] ... ESC \": used for clickable links
            Some(']') => {
                while let Some(c) = chars.next() {
                    if c == '\x07' {
                        break;
                    }
                    if c == '\x1b' {
                        chars.next(); // the '\' after ESC
                        break;
                    }
                }
            }
            // Any other escape is just ESC + one character: both are already skipped
            _ => {}
        }
    }
    out
}

/// Step 2: turn runs of blank lines into a single blank line.
pub fn squeeze_blank(lines: Vec<String>) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for line in lines {
        let blank = line.trim().is_empty();
        let last_was_blank = out.last().is_some_and(|l| l.is_empty());
        if blank && last_was_blank {
            continue;
        }
        out.push(if blank { String::new() } else { line });
    }
    out
}

/// Step 3: the same line many times in a row becomes one line with a counter,
/// like `uniq -c`:  "Waiting for device..." x40  ->  "Waiting for device...  [x40]"
pub fn collapse_repeats(lines: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    let mut previous: Option<String> = None;
    let mut count = 0;

    for line in lines {
        if previous.as_ref() == Some(&line) {
            count += 1;
            continue;
        }
        if let Some(prev) = previous.take() {
            out.push(with_count(prev, count));
        }
        previous = Some(line);
        count = 1;
    }
    if let Some(prev) = previous {
        out.push(with_count(prev, count));
    }
    out
}

fn with_count(line: String, count: usize) -> String {
    if count > 1 {
        format!("{line}  [x{count}]")
    } else {
        line
    }
}

/// "tersify: 5234 -> 48 lines, 412000 -> 3100 chars (99% smaller, ~102225 tokens saved)"
/// Tokens are estimated as characters / 4, a common rule of thumb for English text.
pub fn stats(input: &[String], output: &[String]) -> String {
    let chars = |lines: &[String]| lines.iter().map(|l| l.chars().count() + 1).sum::<usize>();
    let (in_chars, out_chars) = (chars(input), chars(output));
    // checked_div gives None instead of crashing when dividing by zero (empty input).
    // saturating_sub stops at 0: output can be *longer* than input ("a\na" -> "a  [x2]").
    let percent = (out_chars * 100)
        .checked_div(in_chars)
        .map_or(0, |kept| 100usize.saturating_sub(kept));
    format!(
        "tersify: {} -> {} lines, {} -> {} chars ({}% smaller, ~{} tokens saved)",
        input.len(),
        output.len(),
        in_chars,
        out_chars,
        percent,
        in_chars.saturating_sub(out_chars) / 4
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(lines: &[&str]) -> Vec<String> {
        lines.iter().map(|s| s.to_string()).collect()
    }

    #[test]
    fn strips_colours() {
        assert_eq!(strip_ansi("\x1b[31merror\x1b[0m: oops"), "error: oops");
        assert_eq!(strip_ansi("\x1b[1;32mOK\x1b[K"), "OK");
        assert_eq!(strip_ansi("no colours here"), "no colours here");
    }

    #[test]
    fn strips_links() {
        let link = "\x1b]8;;https://example.com\x07click\x1b]8;;\x07";
        assert_eq!(strip_ansi(link), "click");
    }

    #[test]
    fn keeps_last_progress_drawing() {
        assert_eq!(clean_line("10%\r50%\r100% done", false), "100% done");
        assert_eq!(clean_line("\x1b[32mok\x1b[0m   ", false), "ok");
        assert_eq!(clean_line("\x1b[32mok\x1b[0m", true), "\x1b[32mok\x1b[0m");
    }

    #[test]
    fn squeezes_blank_lines() {
        let input = strings(&["a", "", "   ", "", "b", ""]);
        assert_eq!(squeeze_blank(input), strings(&["a", "", "b", ""]));
    }

    #[test]
    fn collapses_repeats() {
        let input = strings(&["wait", "wait", "wait", "done", "wait"]);
        assert_eq!(
            collapse_repeats(input),
            strings(&["wait  [x3]", "done", "wait"])
        );
        assert!(collapse_repeats(vec![]).is_empty());
    }

    #[test]
    fn stats_handles_empty_input() {
        assert_eq!(
            stats(&[], &[]),
            "tersify: 0 -> 0 lines, 0 -> 0 chars (0% smaller, ~0 tokens saved)"
        );
    }

    #[test]
    fn stats_handles_output_longer_than_input() {
        let input = strings(&["a", "a"]);
        let output = collapse_repeats(input.clone());
        assert_eq!(
            stats(&input, &output),
            "tersify: 2 -> 1 lines, 4 -> 8 chars (0% smaller, ~0 tokens saved)"
        );
    }
}
