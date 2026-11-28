**English** | [日本語](gameplay.ja.md)

# Playing rs-gomoku

## Rules

Two players take turns placing a stone on an intersection of an N × N board. The first player plays **Black**, the second plays **White**. The first to line up five stones horizontally, vertically or diagonally wins. If the board fills up first, the game is a draw.

| Rule | Who wins |
|---|---|
| Freestyle (default) | Five **or more** in a row wins. |
| Standard | **Exactly** five in a row wins; a line of six or more (an *overline*) does not count, and the game goes on. |

Renju restrictions (forbidden moves for Black) are not implemented.

## Board size and coordinates

The board can be anything from 7 × 7 to 19 × 19 (default 15 × 15).

- Choose it on the title screen with `z` (9, 11, 13, 15, 19), or start with `--size <N>` for any size from 7 to 19.
- A point is named by a column letter (`a`, `b`, … from the left) and a row number (`1`, `2`, … from the **top**), e.g. `h8` is the centre of a 15 × 15 board. Every letter is used, including `i`.

## Starting a game

Run `rs-gomoku` (or `cargo run --release`) to open the title screen.

| Key | Setting | Values |
|---|---|---|
| `d` | Difficulty | Easy / Normal / Strong |
| `f` | First player (plays Black) | You / CPU |
| `r` | Rule | Freestyle / Standard |
| `z` | Board size | 9 / 11 / 13 / 15 / 19 |
| `l` | Language | English / 日本語 |
| `a` | About screen | One-line summary, rules (fives, overlines under each rule, no forbidden moves, a full board), how to read the evaluation panel and the hint, difficulty levels, controls, version and repository URL. `Esc`, `a` or `q` goes back to the title (`q` does not quit here). It fits in an 80 × 24 terminal whatever the board size |
| `Enter` / `Space` | Start | |
| `q` | Quit | |

The bottom-right corner of the title screen shows the version, e.g. `v0.1.0 (abc1234)`: the package version and the short git commit hash of the build (only the version when the hash could not be read at build time).

The same settings are available as options:

```sh
rs-gomoku --size 19 --rule standard --lang ja
```

## Controls during a game

| Key | Action |
|---|---|
| `←` `↑` `↓` `→` | Move the cursor |
| `Enter` / `Space` | Place a stone at the cursor |
| `h` | Hint: highlight the move the search likes best |
| `e` | Toggle the evaluation panel |
| `s` | Save the current game as a record file (see [replay](replay.md)) |
| `n` | New game |
| `t` / `Esc` | Back to the title screen |
| `q` / `Ctrl-C` | Quit |

The last move is highlighted and new stones fade in. The CPU searches in a background thread, so the screen keeps animating while it thinks, and it briefly highlights its chosen point before playing. When someone wins, the winning line flashes; winning showers the screen with confetti and losing makes it rain. The side panel keeps a win / loss / draw tally for the session.

## The result screen

When the game ends, the whole right-hand column becomes the result panel (the status, tally and move log panels are hidden until the next game). From top to bottom:

- **Headline**: who won, or a draw. The panel border pulses.
- **Miniature and card**: when the terminal can show images, a miniature of the final position — the stones, a red line through the winning five and a dot of the other colour on the last move — and, beside it, a card with the number of moves, the board size, the rule, the difficulty, the session tally and how many hints you used (only when you used one). In a replay the card leaves out the difficulty, the tally and the hints. Without images there is no miniature and the card is drawn alone.
- **Evaluation band** (an **estimate**): one segment per move, coloured by the position *after* that move as seen from your side — **your stone colour** when you are ahead, a **neutral grey-blue** when the game is even, and **the other colour** when you are behind. In a replay it is seen from the first player (Black). A triangle above a segment, in the colour of the side that moved, marks a **blunder**. The band sits on a strip of the board's wood colour so that black segments stay visible. When there are too many moves to give each one 2 pixels (more than about 140 on a 15 × 15 board), the oldest moves are left out and `…` is shown on the left. Without images the band is a row of coloured `■` (a blunder is `▲`), dropping the oldest moves with `…` when it does not fit. While it is being computed, the band shows "Analyzing…".
- **Legend** (`estimate: ■ ahead ■ even ■ behind ▲ blunder`) and the number of blunders on each side.
- **Keys**: `Enter` new game, `s` save, `t` title, `q` quit — in a replay `←` back one move, `g` to the start, `t` title, `q` quit.

How the band is estimated: Gomoku cannot be solved here, so each position after a move is evaluated with the **same search the CPU uses**, at a **fixed depth of 2 moves** with 12 candidates and the VCF check, and never cut off by time — so the same game always gives the same band. The value of a position is the best move's evaluation for the side to move, turned round to your side. A position that has ended uses the real result (a draw is even; under the standard rule an overline does not end the game). A score of 20,000 or more is *ahead* and −20,000 or less *behind*; proved wins and losses count as ahead and behind. A **blunder** is a move after which the mover's own evaluation drops by 50,000 or more, or that throws away a proved win (to even or worse) or walks into a proved loss; a move made in a position that was already a proved loss is never a blunder. The band is computed once, on a background thread, when the game ends (about 1 s for a full 15 × 15 board and under 3 s for a full 19 × 19 board in a release build). See [development](development.md#the-result-band) for how the depth and thresholds were chosen.

## The evaluation panel

Press `e` to analyse the position for the player to move. Candidate points are tinted on the board like a heat map, and the side panel lists the five best moves:

- **Win n** / **Loss n** — a forced result the search has *proved*, ending the game after `n` moves counting this one.
- **+120**, **−40**, … — a heuristic score when nothing is proved; higher is better for the player to move.

Gomoku is too large to solve here, so most moves show a score rather than a proven result. See [strategy](strategy.md) for how the score is computed.

## Language

The interface is in English by default. Switch to Japanese with `l` on the title screen, or start the game with `--lang ja` (this also works for `replay`).

## Terminal images

`--graphics` chooses the terminal image protocol. It is accepted by the game, by `replay` and by `graphics`.

| Value | Meaning |
|---|---|
| `auto` (default) | Query the terminal at start-up and use kitty, iTerm2 or Sixel, in that order, if it supports one. Images stay off inside tmux or GNU screen, when standard input or output is not a terminal, and when the terminal does not answer within two seconds |
| `kitty`, `sixel`, `iterm2` | Use that protocol regardless of the terminal's answer, also inside tmux or GNU screen. The size of one cell in pixels is still asked for; images stay off when standard input or output is not a terminal or that size cannot be found |
| `off` | Never use images |

When images can be used, the board and the title logo are drawn as images:

- **Result screen**: the miniature of the final position and the evaluation band (see [the result screen](#the-result-screen)) are images, placed inside the result panel and never over the board.
- **Board**: the grid of intersections becomes one image of a wood board with grid lines and star points (the centre point and the four corner points on 15 × 15; the points follow the board size). Stones are true circles with a highlight and a soft shadow, and grow from a small stone when placed. The last move has a small dot of the other colour in the middle of the stone. The selected intersection has blue corner brackets, hinted points a green diamond outline, and evaluation candidates a small filled diamond in their evaluation colour. A win is shown by a red line through the centres of the five stones and red rims on those stones; the image does not flash. The column and row labels, the frame and the board title stay text. Game over and replays use the same image.
- **Title logo**: “GOMOKU” in a built-in stroke font with a soft glow, between a black and a white stone, in the same two rows as the text logo. The subtitle stays text. The logo does not move. When the terminal is too narrow for it, the text logo is used.

With `--graphics off`, or when images cannot be used, everything is drawn with text as before. `rs-gomoku graphics` prints the chosen protocol, the cell size in pixels and why it was chosen, together with `TERM`, `TERM_PROGRAM` and whether tmux, screen or SSH is in use, and shows a test image when images are available (press any key to go back). `replay --print` never queries the terminal. With kitty, images are removed when the game exits, including on `Ctrl-C` or a crash.

## Terminal requirements

The required size grows with the board: a width of `3N + 42` cells and a height of `N + 12` (at least 24, or 27 with the evaluation panel open).

| Board | Terminal |
|---|---|
| 9 × 9 | 69 × 24 (69 × 27 with the panel) |
| 15 × 15 | 87 × 27 |
| 19 × 19 | 99 × 31 |

A smaller terminal shows a message asking you to enlarge it. A true-colour (24-bit) terminal is recommended. If box-drawing characters look misaligned in a CJK locale, set your terminal's *East Asian Ambiguous width* to 1 (narrow).
