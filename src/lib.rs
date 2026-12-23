//! tersify: shrink noisy command output so an AI agent (or a human) can read it.
//!
//! The work is a pipeline of small steps. Each step is a plain function
//! that takes lines and gives back lines, and `shrink` chains them:
//!
//!   read lines -> clean each line -> squeeze blank lines -> collapse repeats
//!   -> collapse similar lines -> print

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

    /// Keep lines that are similar but not identical, instead of hiding the middle ones
    #[arg(long)]
    pub keep_similar: bool,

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

    let output = shrink(&input, args.keep_colors, args.keep_similar);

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
pub fn shrink(lines: &[String], keep_colors: bool, keep_similar: bool) -> Vec<String> {
    let cleaned: Vec<String> = lines
        .iter()
        .map(|line| clean_line(line, keep_colors))
        .collect();
    let squeezed = squeeze_blank(cleaned);
    let collapsed = collapse_repeats(squeezed);
    if keep_similar {
        collapsed
    } else {
        collapse_similar(collapsed)
    }
    // TODO (see ROADMAP.md): keep_errors, limit_lines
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

/// Words that mark a line as too important to hide.
const IMPORTANT: [&str; 9] = [
    "error",
    "warn",
    "fail",
    "fatal",
    "panic",
    "exception",
    "missing",
    "denied",
    "not found",
];

/// Runs shorter than this stay as they are: first + marker + last is already 3 lines.
const MIN_SIMILAR: usize = 4;

/// Step 4: many similar lines in a row become the first, a marker, and the last:
///
///   Compiling quote v1.0.47
///   ... (15 similar lines)
///   Compiling clap v4.6.10
pub fn collapse_similar(lines: Vec<String>) -> Vec<String> {
    let mut out = Vec::new();
    // chunk_by cuts the list into runs of neighbours that have the same shape
    for run in lines.chunk_by(|a, b| shape(a).is_some_and(|s| Some(s) == shape(b))) {
        if run.len() < MIN_SIMILAR {
            out.extend_from_slice(run);
            continue;
        }
        out.push(run[0].clone());
        out.push(format!("... ({} similar lines)", run.len() - 2));
        out.push(run[run.len() - 1].clone());
    }
    out
}

/// The "shape" of a line: what is left when we ignore the parts that change.
/// Two lines with the same shape are similar. None means "never hide this line".
///
/// - "Compiling syn v3.0.10"    -> "Compiling"            (an action word: ignore the rest)
/// - "> Task :app:preBuild"     -> "> Task"               (the same thing in Gradle)
/// - "Downloaded 12 of 300 MB"  -> "Downloaded # of # MB" (otherwise: ignore the numbers)
/// - "Artifact 'Web' is skipped" -> "Artifact '' is skipped" (and names in single quotes)
pub fn shape(line: &str) -> Option<String> {
    let lower = line.to_lowercase();
    if IMPORTANT.iter().any(|word| lower.contains(word)) {
        return None;
    }

    let line = strip_timer(line);
    if line.starts_with("> Task ") {
        return Some("> Task".to_string());
    }
    let first_word = line.split_whitespace().next()?;
    let is_action = first_word.starts_with(|c: char| c.is_uppercase())
        && first_word.ends_with("ing")
        && first_word.chars().all(char::is_alphabetic);
    if is_action {
        return Some(first_word.to_string());
    }

    // Only numbers and symbols? That is probably data (IPs, a table), so keep it.
    if !line.contains(char::is_alphabetic) {
        return None;
    }
    let mut masked = String::new();
    let mut rest = line;
    while let Some(c) = rest.chars().next() {
        rest = &rest[c.len_utf8()..];
        // A quote after a letter is an apostrophe ("isn't"), not the start of a name
        let opens_name = c == '\'' && !masked.ends_with(char::is_alphanumeric);
        if opens_name && let Some(end) = rest.find('\'') {
            masked.push_str("''");
            rest = &rest[end + 1..];
        } else if !c.is_ascii_digit() {
            masked.push(c);
        } else if !masked.ends_with('#') {
            masked.push('#'); // one '#' per number, so 9 and 10 look the same
        }
    }
    Some(masked)
}

/// `flutter -v` starts every line with a timer: "[  +19 ms] text" or "[        ] text".
/// Remove it, so that it doesn't make similar lines look different.
fn strip_timer(line: &str) -> &str {
    if let Some((timer, text)) = line.strip_prefix('[').and_then(|l| l.split_once("] ")) {
        let timer = timer.trim();
        if timer.is_empty() || (timer.starts_with('+') && timer.ends_with("ms")) {
            return text;
        }
    }
    line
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
    fn collapses_similar_actions() {
        let input = strings(&[
            "   Compiling quote v1.0.47",
            "   Compiling syn v3.0.10",
            "   Compiling heck v0.5.0",
            "   Compiling clap v4.6.10",
            "    Finished in 8.23s",
        ]);
        assert_eq!(
            collapse_similar(input),
            strings(&[
                "   Compiling quote v1.0.47",
                "... (2 similar lines)",
                "   Compiling clap v4.6.10",
                "    Finished in 8.23s",
            ])
        );
    }

    #[test]
    fn collapses_lines_that_differ_in_numbers() {
        let input = strings(&["got 8 of 11", "got 9 of 11", "got 10 of 11", "got 11 of 11"]);
        assert_eq!(
            collapse_similar(input),
            strings(&["got 8 of 11", "... (2 similar lines)", "got 11 of 11"])
        );
    }

    #[test]
    fn shape_ignores_timers_and_quoted_names() {
        let a = "[  +19 ms] Artifact 'Web' is not required, skipping update.";
        let b = "[        ] Artifact 'GradleWrapper' is not required, skipping update.";
        assert_eq!(shape(a), shape(b));
        assert_eq!(shape("[  +2 ms] > Task :app:x"), shape("> Task :app:y"));
        // apostrophes and other [tags] are normal text
        assert_ne!(shape("it isn't a, it's x"), shape("it isn't b, it's x"));
        assert_ne!(shape("[core] same text"), shape("[docs] same text"));
    }

    #[test]
    fn keeps_short_runs() {
        let input = strings(&["Compiling a", "Compiling b", "Compiling c"]);
        assert_eq!(collapse_similar(input.clone()), input);
    }

    #[test]
    fn never_hides_important_lines() {
        let input = strings(&[
            "Compiling a",
            "Compiling b",
            "Compiling c failed",
            "Compiling d",
            "Compiling e",
            "error: line 1",
            "error: line 2",
            "error: line 3",
            "error: line 4",
        ]);
        assert_eq!(collapse_similar(input.clone()), input);
    }

    #[test]
    fn keeps_data_and_different_text() {
        let numbers = strings(&["10.0.0.1", "10.0.0.2", "10.0.0.3", "10.0.0.4"]);
        assert_eq!(collapse_similar(numbers.clone()), numbers);
        let text = strings(&["one", "two", "three", "four"]);
        assert_eq!(collapse_similar(text.clone()), text);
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
