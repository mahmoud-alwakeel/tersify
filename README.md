# tersify

Shrink noisy command output so AI coding agents (and humans) can read it.

Build logs are long and mostly noise: colour codes, progress bars, the same line
40 times. An AI agent reading that log wastes its context window and your money,
and can miss the one line that matters: the error.

```bash
flutter build ios 2>&1 | tersify --stats
```

Output for the sample log in `tests/inputs/flutter_build.log`:

```
Launching lib/main.dart on iPhone 17 in debug mode...
Running pod install...
Downloading 100%

Waiting for the simulator to boot...  [x25]
Xcode build done.                                            12.4s

Error (Xcode): lib/main.dart:42:7: Error: The getter 'userName' isn't defined.
...
tersify: 39 -> 12 lines, 1438 -> 441 chars (70% smaller, ~249 tokens saved)
```

## What it does today

- Removes colour codes and clickable-link codes
- Keeps only the final state of progress bars (`10%\r50%\r100%` → `100%`)
- Turns runs of blank lines into one
- Collapses repeated lines into one line with a counter (`[x25]`)
- Merges 4 or more similar lines in a row (`Compiling a`, `Compiling b`, ...) into the
  first, `... (N similar lines)`, and the last. Lines that mention errors, warnings or
  failures are never merged this way
- `--stats` shows how much smaller the output got

## Usage

```bash
tersify build.log              # read a file
some-command 2>&1 | tersify    # read from a pipe
tersify --keep-colors build.log
tersify --stats build.log
tersify --keep-similar build.log   # don't merge similar lines
```

## Build and test

```bash
cargo build --release
cargo test
```

## Releases

Push a tag like `v0.1.0`. The GitHub Action in `.github/workflows/release.yml`
builds static Linux binaries for x86_64 and aarch64 and attaches them to the release.
