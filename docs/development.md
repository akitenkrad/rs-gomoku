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
| `src/search.rs` | Pattern evaluation, candidate generation, alpha-beta search with iterative deepening, and VCF search. `evaluate_moves_with_depth` also reports the last depth the iterative deepening finished (to tell a time cut-off apart) |
| `src/analysis.rs` | The estimated evaluation band of the result screen: the value of the position after each move (the CPU's search at a fixed depth, never cut off by time), seen from one side, its three standings and the blunder check. Independent of the UI |
| `src/ai.rs` | Difficulty levels, CPU move selection on a background thread, and a small xorshift RNG |
| `src/record.rs` | Reading and writing `.gmkrec` records, and rebuilding the position after any number of moves |
| `src/i18n.rs` | English and Japanese text for everything the user sees |
| `src/app.rs` | Screens (title, About, game), input, normal and replay modes, background analysis, the result band computed once on a background thread at the end of a game, leaving a replay for the title (`t`), hints used, animations, session tally, confetti and rain |
| `src/ui/mod.rs` | Drawing (including the About screen and the version on the title screen), and the terminal size needed for a given board size. Uses the images below when the terminal can show them, and text otherwise |
| `src/ui/board_image.rs` | The grid of intersections as one image: a wood board with grid lines and star points (drawn once per board size and cell size), glossy stones with a soft shadow, the placing stone growing in, the last-move dot, the selection, hint and evaluation marks, and the winning line. Cached by board state, size, selection, hints, shown evaluation candidates, winning cells, last move, quantised placing progress and cell size |
| `src/ui/result_image.rs` | The result screen images: the miniature of the final position (wood board, grid, stones, the winning line, the last-move dot) and the evaluation band (one segment per move on a wood strip, blunder triangles, keeping only the newest moves when segments would be narrower than 2 pixels). Cached by content, cell size and size in cells |
| `src/ui/title_image.rs` | The “GOMOKU” title logo as one image in the stroke font of term-graphics, between a black and a white stone, cached by cell size and size in cells |
| `src/build_info.rs` | The version string `v0.1.0 (abc1234)` shown on the title and About screens |
| `src/graphics.rs` | Re-exports the terminal image detection of [term-graphics](https://github.com/akitenkrad/rs-term-graphics); the reasons are worded in `i18n.rs` |

The CPU, the hint and the evaluation panel run their searches on a background thread. Each request carries the current game's ID, so a result that arrives after you start a new game or go back to the title is discarded. The result band is computed on a background thread too, with its own job number: moving the replay away from the end, going to the title, leaving the replay with `t` or starting a new game drops it, and an estimate that arrives later is ignored.

## The result band

Each point of the band is `analysis::position_value` of the position after the move: the real result when the game has ended, otherwise the best evaluation returned by `search::evaluate_moves` with `analysis::estimate_limits()` — depth 2, 12 candidates, VCF on, and a time limit of one hour so that the iterative deepening always finishes (`tests/all/analysis.rs` checks the finished depth with `evaluate_moves_with_depth`). The value is turned round to the side the band is seen from (you in a game, the first player in a replay).

**Depth.** Odd depths make the value swing between the sides at every move, because the leaf is scored for the side to move. On `black-wins-15.gmkrec`, seen from Black, depth 1 gives `140, 13700, −11400, 51300, −12300, …` and depth 3 gives `−11400, 50600, −33300, 190000, −32600, …`, while depth 2 gives `13700, 1880, 14260, 3600, 12520, …` and depth 4 `34000, 3740, 33300, 50040, −2480, …`. Of the even depths, depth 4 is too slow for a full board: filling a 15 × 15 board without a five (225 moves, the densest positions) took 9.6 s with up to 88 ms per move, and 22.8 s for 19 × 19 (release, 8 candidates). Depth 2 with 12 candidates and VCF takes about 1.0 s for those 225 moves (at most 8 ms per move) and 2.6 s for 361 moves on 19 × 19 (at most 14 ms); the sample records take 3–15 ms in all. VCF makes forced wins appear as `Win n` / `Loss n` a few moves earlier at almost no cost.

**Thresholds.** The depth-2 values of every sample record (seen from the first player; `cargo test --release -- --ignored --nocapture print_evaluation_table` prints them with the mover's values before and after each move):

| Record | Values after each move |
|---|---|
| `black-wins-15` | 13700, 1880, 14260, 3600, 12520, 5000, −2480, 4440, 33300, Win 5, 9999996, Win 3, Win 2, Win 1, Win 0 |
| `overline-standard` | 2400, 3000, 13700, 140, 11960, 840, 980, Win 1, Loss 3, −1000, Loss 3, −1320, Loss 3 |
| `small-9` | 13700, 1880, 34000, −33300, −50040 |
| `unfinished` | 13700, 1880, 34000, 50040 |

The opening moves wobble by about ±14,000 (the side that has just moved looks better by roughly an open two), so *ahead* starts at **20,000** — just above an open three (18,000) and above that wobble; the first 8 moves of `black-wins-15` stay even and Black is ahead from move 9 (`i7`, 33,300). Scores of ±(10,000,000 − moves) are wins and losses the search proved, and count as such. The largest drop of an unproved score for the mover in these records is 16,740 (`small-9` move 5); a **blunder** needs a drop of **50,000** (about three times that, and below the value of a four, 65,000), or throwing away a proved win, or walking into a proved loss. Blunders found:

- `black-wins-15`: move 10, Bob `j7` — it does not stop Black's win in 5 by fours (VCF): `i8` makes a four on row 8 (f8–i8) and a three on the i file, `j8` is forced, and `i9` makes an open four on the i file. The game then goes exactly that way. Bob's later moves are made in a lost position and are not blunders.
- `overline-standard`: move 8 Bob `g1` (does not stop `e5`, where Black's a5–d5 makes five), 9 Alice `f5` (plays next to the four instead of winning at `e5`; now `e5` would make six, which does not win under the standard rule, and White wins on row 1: `d1` makes two fours, at `b1` and `f1`), 10 Bob `i1` (misses that win), 11 Alice `e5` (the overline: no win, and `d1` is still open), 12 Bob `b2` (misses it again), 13 Alice `h8` (leaves it open again). Three each.
- `small-9` and `unfinished`: none.

## Tests

```sh
cargo test                              # unit and integration tests
cargo test -- --ignored --nocapture     # text dump of the screens, a full game against the CPU, image timing and PNG export
UI_IMAGE_PNG_DIR=/tmp/gomoku cargo test --lib -- --ignored --nocapture png   # write the board and logo images as PNG
UI_IMAGE_PNG_DIR=/tmp/gomoku cargo test --test all -- --ignored --nocapture result_image_png_export   # write the result images as PNG
cargo test --release -- --ignored --nocapture print_trail_time               # time to estimate the band of a full 15 x 15 and 19 x 19 board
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
| `ui_regression.rs` | The text of the title, game, game-over and replay screens at 90 × 27 still matches `tests/all/ui_baseline/`, recorded before image support (the title may differ only in the `a About` key and the version line). The game-over and replay baselines were re-recorded for the result panel and the `g/G`, `t` help row; the board columns are unchanged |
| `analysis.rs` | The band equals the CPU's search called move by move and turned round to each side; the search is never cut off by time; finished games end on the real result, a draw is even and an overline under the standard rule is not a win; the standings and blunders of every sample record; the sign of the value when the side to move can make five; the blunder rule |
| `result_app.rs` | `t` from the middle of a replay and from its result screen goes to the title in normal mode with the default board, rule and first player, and `Enter` then starts an ordinary game; `Esc`/`q` still quit; `g`/`G`/`Home`/`End`; the band is computed once on a background thread and stale estimates are dropped; hints are counted per game |
| `result_screen.rs` | The result panel fills the right column at 7, 9, 13, 15 and 19 on several terminal sizes in both languages with every text whole; replay cards and keys; `g/G` and `t` on the help row; "Analyzing…" until the band arrives; the text band and its `…`; the board image and the result images never overlap |
| `result_images.rs` | Pixels of the miniature (stone colours, the winning line, the last-move dot) and of the band (segment colours by value, blunder triangles in the mover's colour, the wood strip), image sizes, keeping the newest moves of a long game, and the cache |
| `ui_images.rs` | With images on, no text grid, stones, marks or particles inside the board and logo images; labels, frame, board title, side panels and the subtitle still text and unchanged; game over (no flashing) and replays drawn as images; images rebuilt only when their key changes |
