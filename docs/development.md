**English** | [日本語](development.ja.md)

# Development

## Building

```sh
cargo build --release
cargo run --release                      # play
cargo run --release -- replay FILE       # replay a record
```

rs-gomoku uses Rust edition 2024, [ratatui](https://ratatui.rs) for drawing and [clap](https://docs.rs/clap) for the command line. Its structure follows [rs-nim](https://github.com/akitenkrad/rs-nim) and [rs-tic-tac-toe](https://github.com/akitenkrad/rs-tic-tac-toe).

## Source layout

| File | Role |
|---|---|
| `build.rs` | Embeds the short git commit hash as `RS_GOMOKU_GIT_HASH` (`unknown` when git is not available) |
| `src/main.rs` | Command-line parsing (including `--graphics`), the event loop (33 ms tick), terminal set-up and teardown, image detection, the `graphics` subcommand and `replay --print` |
| `src/lib.rs` | Exposes the modules below as a library for the integration tests |
| `src/game.rs` | Board of any size from 7 to 19, rules (freestyle / standard), coordinates and win detection. Independent of the UI |
| `src/search.rs` | Pattern evaluation, candidate generation, alpha-beta search with iterative deepening, and VCF search |
| `src/ai.rs` | Difficulty levels, CPU move selection on a background thread, and a small xorshift RNG |
| `src/record.rs` | Reading and writing `.gmkrec` records, and rebuilding the position after any number of moves |
| `src/i18n.rs` | English and Japanese text for everything the user sees |
| `src/app.rs` | Screens (title, About, game), input, normal and replay modes, background analysis, animations, session tally, confetti and rain |
| `src/ui/mod.rs` | Drawing (including the About screen and the version on the title screen), and the terminal size needed for a given board size. Uses the images below when the terminal can show them, and text otherwise |
| `src/ui/board_image.rs` | The grid of intersections as one image: a wood board with grid lines and star points (drawn once per board size and cell size), glossy stones with a soft shadow, the placing stone growing in, the last-move dot, the selection, hint and evaluation marks, and the winning line. Cached by board state, size, selection, hints, shown evaluation candidates, winning cells, last move, quantised placing progress and cell size |
| `src/ui/title_image.rs` | The “GOMOKU” title logo as one image in the stroke font of term-graphics, between a black and a white stone, cached by cell size and size in cells |
| `src/build_info.rs` | The version string `v0.1.0 (abc1234)` shown on the title and About screens |
| `src/graphics.rs` | Re-exports the terminal image detection of [term-graphics](https://github.com/akitenkrad/rs-term-graphics); the reasons are worded in `i18n.rs` |

The CPU, the hint and the evaluation panel run their searches on a background thread. Each request carries the current game's ID, so a result that arrives after you start a new game or go back to the title is discarded.

## Tests

```sh
cargo test                              # unit and integration tests
cargo test -- --ignored --nocapture     # text dump of the screens, a full game against the CPU, image timing and PNG export
UI_IMAGE_PNG_DIR=/tmp/gomoku cargo test --lib -- --ignored --nocapture png   # write the board and logo images as PNG
cargo test --release -- --ignored --nocapture board_image                    # board image build time (under 2 ms)
cargo clippy --all-targets -- -D warnings
cargo fmt --check
```

The integration tests are built into a single test binary: `tests/all.rs` is the entry point and adds each file in `tests/all/` with `mod`. Add new test files there rather than directly under `tests/`.

| File | What it checks |
|---|---|
| `game.rs` | Fives in all four directions, at edges and corners, overlines under both rules, draws, illegal moves, and the win check against a plain implementation over random games |
| `search.rs` | Shape classification, taking a five, blocking the opponent's five, answering an open three, finding a VCF, and never reporting an unproved win or loss |
| `ai.rs` | Every difficulty plays only legal moves, and Strong answers within its time limit |
| `record.rs`, `record_i18n.rs` | Parsing, every error kind with its line number, the round trip and every sample record; default names per language |
| `app_ui.rs`, `app_i18n.rs`, `i18n.rs` | Replay navigation, saving, background thinking, and rendering every screen in both languages at 9, 15 and 19 at the minimum size |
| `cli.rs` | `replay --print` output and errors |
| `regression.rs`, `regression/` | Boundary cases, state transitions and background-thread timing found while testing |
| `about.rs` | Opening and leaving the About screen, its text fitting in 80 × 24 in both languages, and the `a About` key and version on the title screen |
| `graphics.rs` | The embedded version, keeping the image detection result in the app, the wording of every detection reason, and `graphics` without a terminal |
| `ui_regression.rs` | The text of the title, game, game-over and replay screens at 90 × 27 still matches `tests/all/ui_baseline/`, recorded before image support (the title may differ only in the `a About` key and the version line) |
| `ui_images.rs` | With images on, no text grid, stones, marks or particles inside the board and logo images; labels, frame, board title, side panels and the subtitle still text and unchanged; game over (no flashing) and replays drawn as images; images rebuilt only when their key changes |
