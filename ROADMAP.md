# Roadmap

Next steps, in a sensible order. Each one is a new function in `src/lib.rs`, added to
`shrink()`, with a unit test. Several match the weekly course exercises, so you can reuse
what you learn there.

**Deadlines:** ideas/prototype on **9 Dec**; final project on **21 Jan 2027** (end of day).

## Features

1. **Collapse similar lines** (`collapse_similar`). Like the `uniq_rs` exercise.
   `Compiling foo v1.0`, `Compiling bar v2.3`, ... are different lines, but the same shape.
   Idea: make a "shape" of each line by replacing every digit with `#`
   (`Downloading 12/300` → `Downloading ##/###`). If many lines in a row share a shape,
   keep the first and last and write `... (N similar lines)` between them.

2. **Errors only, with context** (`--errors`, `-C 3`). Like the `grep_rs` exercise.
   Keep lines containing `error`, `warning`, `failed`, `panic`, `exception` (ignore case),
   plus N lines before and after each one. Put `--` between groups, like `grep -C`.

3. **Limit the length** (`--max-lines 200`). Like `head_rs` and `tail_rs`.
   If the output is still too long, keep the first part and the last part
   (the end of a build log usually matters most) with `... N lines hidden ...` in between.

4. **Run a command** (`tersify -- flutter build ios`). Like the "Applications and
   Systems Programming" lecture. Run the command, capture stdout and stderr together
   (look at `std::io::pipe()` and `std::process::Command`), shrink the result, and exit
   with the command's own exit code so the agent still knows whether it failed.

## Shipping (required for the exam)

5. **GitHub repo** with this code. Tag `v0.1.0` to run the release workflow; check that
   the aarch64 binary appears on the release page.

6. **GitHub Pages website** (`docs/` folder or a `gh-pages` branch): the problem in one
   sentence, a before/after demo, install instructions, download links for the binaries,
   and who it's for.

7. **Marketing**: target group, where they hang out, 2-3 posts, and how you'd charge
   (see IDEA.md).

## Exam upload checklist (exp.th-deg.de)

- [ ] Link to the GitHub repo
- [ ] `Cargo.toml`
- [ ] `src/main.rs`
- [ ] `src/lib.rs`
- [ ] aarch64 binary, linked from the website
- [ ] (bonus) binaries for more platforms
