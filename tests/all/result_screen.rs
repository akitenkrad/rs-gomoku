//! 終局の結果の枠（右の列全体）: 見出し・縮図とカード・推定の帯・凡例・悪手の数・キー．

use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use ratatui::style::Color;
use ratatui::text::Line;
use rs_gomoku::analysis::{Standing, TrailPoint, estimate_limits, evaluation_trail};
use rs_gomoku::app::{App, ResultTrail, Screen};
use rs_gomoku::game::{MAX_BOARD_SIZE, MIN_BOARD_SIZE, Rule, Side, Stone};
use rs_gomoku::graphics::{CellPixels, GraphicsDetection, GraphicsMode, GraphicsReason};
use rs_gomoku::i18n::{Lang, Msg};
use rs_gomoku::record::Record;
use rs_gomoku::search::Evaluation;
use rs_gomoku::ui::board_image::board_cells;
use rs_gomoku::ui::result_image::{BandSegment, band_segments};
use rs_gomoku::ui::{BOARD_BG, draw, minimum_terminal_size, result_area, text_band};

use super::analysis::record;
use super::ui_regression::{BASELINE_HEIGHT, BASELINE_WIDTH, render_at};

/// 人間（先手・黒）が b 列に縦 5 つで勝った直後の通常の対局．CPU（白）は c 列に 4 つ．帯はこの場で求める．
fn human_win(lang: Lang, size: usize) -> App {
    let mut app = App::new(size, Rule::Freestyle).with_lang(lang);
    app.start();
    for row in 0..5 {
        for (column, side) in [(1, Side::Human), (2, Side::Cpu)] {
            if side == Side::Cpu && row == 4 {
                continue;
            }
            let stone = app.game.stone_for(side);
            let cell = row * size + column;
            app.game.play(cell).unwrap();
            app.log.push((side, stone, cell));
        }
    }
    assert!(app.game.is_over());
    app.display_outcome = app.game.outcome();
    app.screen = Screen::GameOver;
    app.message = Msg::HumanWins.text(lang).into();
    app.stats.wins = 3;
    app.stats.losses = 1;
    app.hints_used = 2;
    app.compute_result_trail_now();
    app
}

/// 棋譜を最後まで進めたリプレイの結果画面．帯はこの場で求める．
fn replay_end(lang: Lang, record: Record) -> App {
    let mut app = App::new_replay(record, Duration::from_millis(1_500), true, false, lang);
    app.on_key(KeyEvent::from(KeyCode::End));
    assert_eq!(app.screen, Screen::GameOver);
    app.compute_result_trail_now();
    app
}

fn render_buffer(app: &App, width: u16, height: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw(frame, app)).unwrap();
    terminal.backend().buffer().clone()
}

/// 領域の文字を行ごとに取り出す（全角文字の後ろの空きセルは飛ばす）．
fn region_text(buffer: &Buffer, rect: Rect) -> String {
    let mut lines = Vec::new();
    for y in rect.y..rect.bottom() {
        let mut line = String::new();
        let mut skip = 0;
        for x in rect.x..rect.right() {
            if skip > 0 {
                skip -= 1;
                continue;
            }
            let symbol = buffer[(x, y)].symbol();
            // 画像を置いたセルはエスケープ列を持つ（幅を数えずに 1 字の印にする）．
            if symbol.starts_with('\u{1b}') {
                line.push('▒');
                continue;
            }
            line.push_str(symbol);
            skip = Line::raw(symbol).width().saturating_sub(1);
        }
        lines.push(line);
    }
    lines.join("\n")
}

/// 結果の枠の文字だけ（右の列）．
fn result_text(app: &App, width: u16, height: u16) -> String {
    let buffer = render_buffer(app, width, height);
    region_text(&buffer, result_area(Rect::new(0, 0, width, height)))
}

fn assert_contains_all(text: &str, expected: &[String], context: &str) {
    for item in expected {
        assert!(text.contains(item.as_str()), "{context}: missing {item:?}\n{text}");
    }
}

fn legend_words(lang: Lang) -> Vec<String> {
    [Msg::Estimate, Msg::Ahead, Msg::Even, Msg::Behind, Msg::Blunder]
        .iter()
        .map(|message| message.text(lang).to_string())
        .collect()
}

fn trail_points(app: &App) -> Vec<TrailPoint> {
    match &app.result_trail {
        ResultTrail::Ready(trail) => trail.points.clone(),
        other => panic!("the trail is not ready: {other:?}"),
    }
}

/// 試す端末の大きさ: 最小の大きさと，それより広い・高い大きさ．90×27 に収まる盤なら 90×27 も．
fn terminals(size: usize) -> Vec<(u16, u16)> {
    let (min_width, min_height) = minimum_terminal_size(size, false);
    let mut terminals = vec![(min_width, min_height), (min_width + 13, min_height + 4)];
    let (eval_width, eval_height) = minimum_terminal_size(size, true);
    if (eval_width, eval_height) != (min_width, min_height) {
        terminals.push((eval_width, eval_height));
    }
    if min_width <= BASELINE_WIDTH && min_height <= BASELINE_HEIGHT {
        terminals.push((BASELINE_WIDTH, BASELINE_HEIGHT));
    }
    terminals
}

const SIZES: [usize; 5] = [MIN_BOARD_SIZE, 9, 13, 15, MAX_BOARD_SIZE];

#[test]
fn normal_result_keeps_every_text_whole_at_every_size() {
    for lang in [Lang::En, Lang::Ja] {
        for size in SIZES {
            let app = human_win(lang, size);
            let points = trail_points(&app);
            let blunders = points.iter().filter(|point| point.blunder).count();
            let counts = rs_gomoku::analysis::blunder_counts(&points);
            for (width, height) in terminals(size) {
                let text = result_text(&app, width, height);
                let context = format!("{lang:?} {size}x{size} on {width}x{height}");
                let mut expected = vec![
                    Msg::HumanWins.text(lang).to_string(),
                    lang.moves_count(9),
                    lang.card_item(Msg::Board.text(lang), &lang.board_size(size)),
                    lang.card_item(Msg::Rule.text(lang), Rule::Freestyle.label(lang)),
                    lang.card_item(Msg::Difficulty.text(lang), app.difficulty.label(lang)),
                    Msg::SessionScore.text(lang).to_string(),
                    lang.compact_stats(3, 1, 0),
                    lang.hints_used(2),
                    format!(
                        "{}  {} {}  CPU {}",
                        Msg::Blunders.text(lang),
                        lang.default_human_name(),
                        counts.human,
                        counts.cpu
                    ),
                ];
                for message in [Msg::NewGame, Msg::Save, Msg::Title, Msg::Quit] {
                    expected.push(message.text(lang).to_string());
                }
                expected.extend(legend_words(lang));
                assert_contains_all(&text, &expected, &context);
                // 9 手の帯（悪手は ▲）と凡例の ■ 3 つ・▲ 1 つ．
                assert_eq!(text.matches('■').count(), 9 - blunders + 3, "{context}\n{text}");
                assert_eq!(text.matches('▲').count(), blunders + 1, "{context}\n{text}");
                // 終局中は情報・戦績・手の記録の枠を出さない．
                let screen = render_at(&app, width, height);
                assert!(!screen.contains(Msg::MoveLog.text(lang)), "{context}\n{screen}");
                assert!(!screen.contains(Msg::Status.text(lang)), "{context}\n{screen}");
            }
        }
    }
}

#[test]
fn hints_appear_on_the_card_only_when_used() {
    for lang in [Lang::En, Lang::Ja] {
        let mut app = human_win(lang, 15);
        app.hints_used = 0;
        let text = result_text(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
        assert!(!text.contains(Msg::HintsUsed.text(lang)), "{text}");
    }
}

#[test]
fn replay_result_omits_play_only_lines_and_lists_the_replay_keys() {
    for lang in [Lang::En, Lang::Ja] {
        let app = replay_end(lang, record("black-wins-15.gmkrec"));
        for (width, height) in terminals(app.game.size) {
            let text = result_text(&app, width, height);
            let context = format!("{lang:?} {width}x{height}");
            let mut expected = vec![
                lang.winner("Alice"),
                lang.moves_count(15),
                lang.card_item(Msg::Board.text(lang), &lang.board_size(15)),
                lang.card_item(Msg::Rule.text(lang), Rule::Freestyle.label(lang)),
                format!("{}  Alice 0  Bob 1", Msg::Blunders.text(lang)),
            ];
            for message in [Msg::BackOne, Msg::Beginning, Msg::Title, Msg::Quit] {
                expected.push(message.text(lang).to_string());
            }
            expected.extend(legend_words(lang));
            assert_contains_all(&text, &expected, &context);
            for forbidden in [
                Msg::Difficulty.text(lang),
                Msg::SessionScore.text(lang),
                Msg::HintsUsed.text(lang),
                Msg::NewGame.text(lang),
                Msg::Save.text(lang),
            ] {
                assert!(!text.contains(forbidden), "{context}: {forbidden:?} in a replay\n{text}");
            }
            // 結果の枠のキーは `Home/End` ではなく `g`．
            assert!(!text.contains("Home"), "{text}");
            assert_eq!(text.matches('▲').count(), 1 + 1, "{context}: one blunder plus the legend\n{text}");
            assert_eq!(text.matches('■').count(), 14 + 3, "{context}\n{text}");
        }
    }
}

#[test]
fn the_standard_rule_and_an_unfinished_record_show_on_the_card() {
    for lang in [Lang::En, Lang::Ja] {
        let app = replay_end(lang, record("overline-standard.gmkrec"));
        let text = result_text(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
        assert_contains_all(
            &text,
            &[
                Msg::EndOfRecord.text(lang).to_string(),
                lang.card_item(Msg::Rule.text(lang), Rule::Standard.label(lang)),
                lang.card_item(Msg::Board.text(lang), &lang.board_size(9)),
                format!("{}  Alice 3  Bob 3", Msg::Blunders.text(lang)),
            ],
            &format!("{lang:?}"),
        );
    }
}

#[test]
fn replay_help_row_uses_g_and_capital_g_and_lists_the_title_key() {
    for lang in [Lang::En, Lang::Ja] {
        for end in [false, true] {
            let mut app = App::new_replay(record("black-wins-15.gmkrec"), Duration::from_millis(1_500), true, false, lang);
            app.on_key(KeyEvent::from(KeyCode::End));
            if !end {
                app.on_key(KeyEvent::from(KeyCode::Left));
            }
            for (width, height) in terminals(app.game.size) {
                let screen = render_at(&app, width, height);
                let help = screen.lines().rev().take(4).collect::<Vec<_>>().join("\n");
                for item in [
                    "g/G",
                    Msg::BeginningEnd.text(lang),
                    Msg::Title.text(lang),
                    Msg::Quit.text(lang),
                    Msg::PlayPause.text(lang),
                    Msg::PreviousNext.text(lang),
                    Msg::Speed.text(lang),
                    Msg::Evaluation.text(lang),
                ] {
                    assert!(help.contains(item), "{lang:?} {width}x{height}: missing {item:?}\n{help}");
                }
                assert!(!help.contains("Home/End"), "{help}");
            }
        }
    }
}

#[test]
fn game_over_hides_the_side_panels_and_stepping_back_in_a_replay_restores_them() {
    for lang in [Lang::En, Lang::Ja] {
        let mut app = replay_end(lang, record("black-wins-15.gmkrec"));
        let end = render_at(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
        assert!(!end.contains(Msg::MoveLog.text(lang)), "{end}");
        assert!(!end.contains(Msg::Status.text(lang)), "{end}");
        assert!(end.contains(Msg::Estimate.text(lang)), "{end}");

        app.on_key(KeyEvent::from(KeyCode::Left));
        assert_eq!(app.screen, Screen::Playing);
        assert_eq!(app.result_trail, ResultTrail::Idle);
        let back = render_at(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
        assert!(back.contains(Msg::MoveLog.text(lang)), "{back}");
        assert!(back.contains(Msg::Status.text(lang)), "{back}");
        assert!(!back.contains(Msg::Estimate.text(lang)), "{back}");
        assert!(!back.contains(Msg::Result.text(lang)), "{back}");
    }
}

#[test]
fn the_band_shows_analyzing_until_the_estimate_arrives() {
    for lang in [Lang::En, Lang::Ja] {
        let mut app = App::new_replay(record("black-wins-15.gmkrec"), Duration::from_millis(1_500), true, false, lang);
        app.on_key(KeyEvent::from(KeyCode::End));
        assert_eq!(app.result_trail, ResultTrail::Solving);
        let solving = result_text(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
        assert!(solving.contains(Msg::Analyzing.text(lang)), "{solving}");
        assert!(!solving.contains(Msg::Blunders.text(lang)), "{solving}");
        // 凡例は «推定» と明記して計算中も出しておく．
        assert!(solving.contains(Msg::Estimate.text(lang)), "{solving}");

        assert!(app.wait_for_result_trail(Duration::from_secs(30)));
        let ready = result_text(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
        assert!(!ready.contains(Msg::Analyzing.text(lang)), "{ready}");
        assert!(ready.contains(Msg::Blunders.text(lang)), "{ready}");
        assert_eq!(ready.matches(['■', '▲']).count(), 15 + 4, "fifteen moves plus the legend\n{ready}");
    }
}

fn stone_for(first: Side) -> impl Fn(Side) -> Stone {
    move |side| if side == first { Stone::Black } else { Stone::White }
}

#[test]
fn text_band_colours_squares_by_value_on_the_wood_colour_and_marks_blunders() {
    let record = record("overline-standard.gmkrec");
    let points = evaluation_trail(record.size, record.rule, record.first, &record.moves, record.first, estimate_limits());
    let segments = band_segments(&points, record.first, stone_for(record.first));
    let line = text_band(&points, &segments, 32);
    assert_eq!(line.spans.len(), 13);
    let rgb = |rgb: (u8, u8, u8)| Some(Color::Rgb(rgb.0, rgb.1, rgb.2));
    for ((span, point), segment) in line.spans.iter().zip(&points).zip(&segments) {
        assert_eq!(span.content, if point.blunder { "▲" } else { "■" });
        assert_eq!(span.style.fg, rgb(segment.color));
        // 黒石の色は暗い背景では見えないので，帯と同じ木目の色の地に描く．
        assert_eq!(span.style.bg, rgb(BOARD_BG));
    }
}

#[test]
fn text_band_drops_the_oldest_moves_with_an_ellipsis() {
    let point = TrailPoint {
        mover: Side::Human,
        cell: 0,
        value: Evaluation::Score(0),
        standing: Standing::Even,
        blunder: false,
    };
    let mut points = vec![point; 225];
    points[224].blunder = true;
    let segments = vec![
        BandSegment {
            color: (1, 2, 3),
            blunder: None
        };
        225
    ];
    let line = text_band(&points, &segments, 32);
    assert_eq!(line.width(), 32);
    assert_eq!(line.spans[0].content, "…");
    assert_eq!(line.spans.len(), 32);
    assert_eq!(line.spans[31].content, "▲", "the newest move is kept");
    assert_eq!(
        text_band(&points[..32], &segments[..32], 32).spans.len(),
        32,
        "32 moves fit without an ellipsis"
    );
}

fn graphics_on(app: &mut App) {
    app.set_graphics_detection(GraphicsDetection {
        mode: GraphicsMode::Kitty,
        cell_pixels: Some(CellPixels::new(9, 20)),
        reason: GraphicsReason::QueryUnavailable,
    });
}

/// 盤の画像の領域（文字の描画と同じ計算．`ui_images.rs` の `image_rect` と同じ）．
fn board_image_rect(size: usize, width: u16, height: u16) -> Rect {
    let area = Rect::new(0, 3, width - 34, height - 7);
    let (w, h) = (size as u16 * 3 + 5, size as u16 + 3);
    let board = Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h);
    let (columns, rows) = board_cells(size);
    Rect::new(board.x + 3, board.y + 2, columns, rows)
}

/// 画像を置いたセル（画像のエスケープ列を持つ）の位置．
fn image_anchors(buffer: &Buffer) -> Vec<(u16, u16)> {
    let width = buffer.area.width;
    buffer
        .content
        .iter()
        .enumerate()
        .filter(|(_, cell)| cell.symbol().starts_with('\u{1b}'))
        .map(|(index, _)| (index as u16 % width, index as u16 / width))
        .collect()
}

#[test]
fn the_board_image_and_the_result_images_never_overlap() {
    for size in SIZES {
        for lang in [Lang::En, Lang::Ja] {
            for (width, height) in terminals(size) {
                let mut app = human_win(lang, size);
                graphics_on(&mut app);
                let buffer = render_buffer(&app, width, height);
                let board = board_image_rect(size, width, height);
                let result = result_area(Rect::new(0, 0, width, height));
                let context = format!("{size}x{size} on {width}x{height} {lang:?}");
                assert!(board.right() <= result.x, "{context}: board {board:?} result {result:?}");
                let anchors = image_anchors(&buffer);
                // 盤・縮図・帯の 3 枚（盤は画像の左上に置く）．
                assert_eq!(anchors.len(), 3, "{context}: {anchors:?}");
                assert!(anchors.contains(&(board.x, board.y)), "{context}: board image missing");
                for &(x, y) in anchors.iter().filter(|&&anchor| anchor != (board.x, board.y)) {
                    assert!(
                        x > result.x && x < result.right() - 1 && y > result.y && y < result.bottom() - 1,
                        "{context}: result image at ({x}, {y}) outside {result:?}"
                    );
                }
                assert_eq!(app.result_images.borrow().build_count(), 2, "{context}");
                // 結果の枠の文字（見出し・カード・凡例・キー）は画像を使っても切れずに出る．
                let text = region_text(&buffer, result);
                let mut expected = vec![
                    Msg::HumanWins.text(lang).to_string(),
                    lang.moves_count(9),
                    lang.card_item(Msg::Difficulty.text(lang), app.difficulty.label(lang)),
                    lang.hints_used(2),
                ];
                expected.extend(legend_words(lang));
                for message in [Msg::NewGame, Msg::Save, Msg::Title, Msg::Quit] {
                    expected.push(message.text(lang).to_string());
                }
                assert_contains_all(&text, &expected, &context);
            }
        }
    }
}

#[test]
fn result_images_are_not_used_without_graphics() {
    let app = human_win(Lang::En, 15);
    let buffer = render_buffer(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
    assert!(image_anchors(&buffer).is_empty());
    assert!(app.result_images.borrow().is_empty());
}

/// 受け皿（画像なし）の結果画面とリプレイの途中の画面を 90×27 で書き出す（目で確かめる用）．
#[test]
#[ignore = "screen dump for visual inspection"]
fn dump_result_fallback_screens() {
    for lang in [Lang::En, Lang::Ja] {
        let normal = human_win(lang, 15);
        println!("== {lang:?} normal result 90x27\n{}", render_at(&normal, BASELINE_WIDTH, BASELINE_HEIGHT));
        let replay = replay_end(lang, record("black-wins-15.gmkrec"));
        println!("== {lang:?} replay result 90x27\n{}", render_at(&replay, BASELINE_WIDTH, BASELINE_HEIGHT));
        let mut midway = App::new_replay(record("black-wins-15.gmkrec"), Duration::from_millis(1_500), true, false, lang);
        midway.on_key(KeyEvent::from(KeyCode::End));
        for _ in 0..5 {
            midway.on_key(KeyEvent::from(KeyCode::Left));
        }
        println!("== {lang:?} replay midway 90x27\n{}", render_at(&midway, BASELINE_WIDTH, BASELINE_HEIGHT));
    }
}
