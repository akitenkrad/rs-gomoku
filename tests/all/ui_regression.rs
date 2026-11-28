//! 画像対応の前に記録した文字の画面（`tests/all/ui_baseline/`）との突き合わせ．
//!
//! アニメーション・紙吹雪・探索は時刻と乱数に依存するので，局面は手を直接適用して作り，
//! 評価は固定の値を与える．

use std::time::Duration;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::text::Line;
use rs_gomoku::app::{App, Screen};
use rs_gomoku::build_info::short_version;
use rs_gomoku::game::{Rule, Side};
use rs_gomoku::i18n::{Lang, Msg};
use rs_gomoku::record::Record;
use rs_gomoku::search::Evaluation;
use rs_gomoku::ui::draw;

/// 基準の画面の大きさ．15×15 の盤に評価の欄まで出すには `minimum_terminal_size(15, true)` の
/// 87×27 が要る．幅は他のゲームの 90 にそろえ，高さは 26 では足りないので 27 にした．
pub(crate) const BASELINE_WIDTH: u16 = 90;
pub(crate) const BASELINE_HEIGHT: u16 = 27;

const SIZE: usize = 15;

fn cell(column: usize, row: usize) -> usize {
    row * SIZE + column
}

/// TestBackend の画面を 1 行ずつの文字列にする．全角文字の後ろの空きセルは飛ばす．
pub(crate) fn render_at(app: &App, width: u16, height: u16) -> String {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw(frame, app)).unwrap();
    let buffer = terminal.backend().buffer();
    let mut output = String::new();
    for y in 0..height {
        let mut skip = 0;
        for x in 0..width {
            if skip > 0 {
                skip -= 1;
                continue;
            }
            let symbol = buffer[(x, y)].symbol();
            output.push_str(symbol);
            skip = Line::raw(symbol).width().saturating_sub(1);
        }
        output.push('\n');
    }
    for line in output.lines() {
        assert!(Line::raw(line).width() <= usize::from(width), "line exceeds {width} columns: {line:?}");
    }
    output
}

fn played(lang: Lang, moves: &[usize]) -> App {
    let mut app = App::new(SIZE, Rule::Freestyle).with_lang(lang);
    app.start();
    for &cell in moves {
        let side = app.game.to_move;
        let stone = app.game.stone_for(side);
        app.game.play(cell).unwrap();
        app.log.push((side, stone, cell));
        app.cursor = cell;
    }
    app
}

fn replay_record() -> Record {
    Record {
        size: SIZE,
        rule: Rule::Freestyle,
        first: Side::Human,
        names: [Some("Alice".into()), Some("Bob".into())],
        moves: vec![
            cell(7, 7),
            cell(8, 8),
            cell(7, 6),
            cell(7, 8),
            cell(7, 5),
            cell(6, 8),
            cell(7, 4),
            cell(9, 8),
            cell(7, 3),
        ],
    }
}

/// 基準の 4 画面（タイトル・対局中・終局・リプレイの途中）．
pub(crate) fn baseline_screens(lang: Lang) -> [(&'static str, App); 4] {
    let title = App::new(SIZE, Rule::Freestyle).with_lang(lang);

    // 対局中: 6 手進めて人の手番．評価の欄を開き，ヒントの交点にカーソルがある．
    let mut playing = played(lang, &[cell(7, 7), cell(8, 8), cell(8, 6), cell(6, 8), cell(9, 5), cell(7, 8)]);
    playing.message = Msg::HumanTurn.text(lang).into();
    playing.show_evaluation = true;
    playing.evaluations = vec![
        (cell(5, 8), Evaluation::Score(1840)),
        (cell(10, 4), Evaluation::Score(960)),
        (cell(9, 8), Evaluation::Score(410)),
        (cell(6, 6), Evaluation::Score(-35)),
        (cell(4, 8), Evaluation::Loss(2)),
        (cell(10, 8), Evaluation::Loss(2)),
    ];
    playing.hint_cells = vec![cell(5, 8)];
    playing.cursor = cell(5, 8);
    assert!(playing.human_can_act());

    // 終局: 人が縦に 5 つ並べて勝った直後．
    let mut game_over = played(
        lang,
        &[
            cell(7, 3),
            cell(8, 3),
            cell(7, 4),
            cell(8, 4),
            cell(7, 5),
            cell(8, 5),
            cell(7, 6),
            cell(8, 6),
            cell(7, 7),
        ],
    );
    game_over.display_outcome = game_over.game.outcome();
    assert!(game_over.display_outcome.is_some());
    game_over.screen = Screen::GameOver;
    game_over.message = Msg::HumanWins.text(lang).into();
    game_over.stats.wins = 1;
    // 結果の枠の推定の帯はこの場で求める（別スレッドを待たない）．
    game_over.compute_result_trail_now();

    // リプレイ: `→` は着手のアニメーション（実時間）を始めるので，`End` と `←` で途中の局面へ移る．
    let mut replay = App::new_replay(replay_record(), Duration::from_millis(1_500), true, false, lang);
    replay.on_key(KeyEvent::from(KeyCode::End));
    replay.on_key(KeyEvent::from(KeyCode::Left));
    replay.on_key(KeyEvent::from(KeyCode::Left));

    [("title", title), ("playing", playing), ("game_over", game_over), ("replay", replay)]
}

#[test]
fn ui_text_dumps_match_pre_graphics_baseline() {
    let expected = [
        (
            Lang::En,
            [
                include_str!("ui_baseline/en/title.txt"),
                include_str!("ui_baseline/en/playing.txt"),
                include_str!("ui_baseline/en/game_over.txt"),
                include_str!("ui_baseline/en/replay.txt"),
            ],
        ),
        (
            Lang::Ja,
            [
                include_str!("ui_baseline/ja/title.txt"),
                include_str!("ui_baseline/ja/playing.txt"),
                include_str!("ui_baseline/ja/game_over.txt"),
                include_str!("ui_baseline/ja/replay.txt"),
            ],
        ),
    ];

    for (lang, expected) in expected {
        for ((name, app), expected) in baseline_screens(lang).into_iter().zip(expected) {
            let actual = render_at(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
            if name != "title" {
                assert_eq!(actual, expected, "{lang:?} {name}");
                continue;
            }

            // タイトルで変わってよいのは，操作の行の `a About` と右下のバージョンの 1 行だけ．
            let actual_lines = actual.lines().collect::<Vec<_>>();
            let expected_lines = expected.lines().collect::<Vec<_>>();
            assert_eq!(actual_lines.len(), expected_lines.len(), "{lang:?} {name}");
            let quit = Msg::Quit.text(lang);
            let quit_row = expected_lines
                .iter()
                .position(|line| line.contains(quit))
                .expect("baseline title has the quit row");
            let last_row = expected_lines.len() - 1;
            for (row, (actual, expected)) in actual_lines.iter().zip(&expected_lines).enumerate() {
                if row == quit_row {
                    let quit_end = expected.find(quit).unwrap() + quit.len();
                    assert_eq!(&actual[..quit_end], &expected[..quit_end], "{lang:?} title quit prefix");
                    assert!(actual.contains(Msg::About.text(lang)), "{lang:?} title lacks About: {actual}");
                    let actual_border = Line::raw(&actual[..actual.rfind('│').unwrap()]).width();
                    let expected_border = Line::raw(&expected[..expected.rfind('│').unwrap()]).width();
                    assert_eq!(actual_border, expected_border, "{lang:?} title quit border");
                    assert_eq!(
                        actual[actual.rfind('│').unwrap()..],
                        expected[expected.rfind('│').unwrap()..],
                        "{lang:?} title quit suffix"
                    );
                } else if row == last_row {
                    assert_eq!(expected.trim(), "", "{lang:?} baseline title bottom line");
                    assert_eq!(actual.trim(), short_version(), "{lang:?} title version");
                    assert!(actual.ends_with(&format!("{} ", short_version())), "{lang:?} {actual:?}");
                } else {
                    assert_eq!(*actual, *expected, "{lang:?} title row {row}");
                }
            }
        }
    }
}
