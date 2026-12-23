# Project idea: tersify (draft for 9 December)

**Challenge:** The Agentic OS. Make command output more specific and efficient for AI agents.

## The problem

I build Flutter apps and use AI coding agents (Claude Code, Cursor, Copilot) every day.
When a build fails, the agent reads the build log. A Flutter iOS build log can be
thousands of lines: colour codes, progress bars, "Waiting for..." repeated dozens of
times. The agent spends its limited context window (and my money) on noise, and
sometimes misses the actual error buried in the middle.

## Who has this problem

Developers who use AI coding agents. Especially mobile developers (Flutter, Xcode,
Gradle), whose build tools are some of the noisiest.

## The solution

`tersify` is a small, fast command-line filter. Pipe any output through it and it keeps
what matters:

```bash
flutter build ios 2>&1 | tersify
```

- strips colour codes and progress-bar redraws
- collapses repeated and near-identical lines
- (planned) keeps only errors and warnings plus a few lines of context
- (planned) `tersify -- <command>` runs a command for the agent and returns the short version
- shows how many tokens it saved

## Business model (to decide)

- Free and open source CLI, to get users and GitHub stars
- Optional: paid rule packs tuned for specific toolchains (Xcode, Gradle, Flutter, Docker)
- Optional: GitHub Sponsors

## Marketing

- GitHub Pages site with a before/after demo and token savings
- Posts where AI-agent users are: r/rust, r/FlutterDev, Hacker News "Show HN", dev.to, LinkedIn
- A short screen recording: a 5,000-line build log becoming 40 lines

## Prototype status

Working v0.1: colour/progress-bar stripping, blank-line squeezing, repeat collapsing,
`--stats`. On a sample Flutter build log: 39 → 12 lines, 70% smaller.

What I learned from testing: on a real verbose `cargo build -vv` log it only saved 1%,
because those lines are long and all different, not repeated. That's why the next
features matter most: collapsing *similar* lines, and an errors-only mode.

Update 23 Dec: similar lines are now merged. A normal `cargo build` log gets 76% smaller
(19 → 4 lines), a real `flutter build apk -v` log 19% (3174 → 2953 lines). The verbose
cargo log still saves only 1%. The errors-only mode is next.
