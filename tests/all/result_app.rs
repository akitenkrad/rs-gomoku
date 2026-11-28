//! 結果画面の状態: 推定の帯を別スレッドで求めること，古い計算を捨てること，リプレイの `t`（タイトルへ）とキー．

use std::time::Duration;

use ratatui::crossterm::event::{KeyCode, KeyEvent};
use rs_gomoku::app::{App, Mode, ResultTrail, Screen};
use rs_gomoku::game::{DEFAULT_BOARD_SIZE, Rule, Side};
use rs_gomoku::i18n::Lang;
use rs_gomoku::record::Record;

use super::analysis::record;

fn press(app: &mut App, code: KeyCode) {
    app.on_key(KeyEvent::from(code));
}

/// 9 路・CPU 先手の棋譜（通常の起動の既定と違う盤の大きさ・先手）．
fn small_cpu_first_record() -> Record {
    let record = record("small-9.gmkrec");
    assert_eq!(record.size, 9);
    assert_eq!(record.first, Side::Cpu);
    record
}

/// 標準ルールの棋譜（通常の起動の既定と違うルール）．
fn standard_rule_record() -> Record {
    let record = record("overline-standard.gmkrec");
    assert_eq!(record.rule, Rule::Standard);
    assert_ne!(record.size, DEFAULT_BOARD_SIZE);
    record
}

/// リプレイが通常の対局モードに戻ってタイトルにいること，リプレイの状態が残っていないこと．
fn assert_left_replay_for_title(app: &App) {
    assert!(matches!(app.mode, Mode::Normal));
    assert!(app.replay().is_none());
    assert_eq!(app.screen, Screen::Title);
    assert!(!app.should_quit);
    assert!(app.placement.is_none(), "no placing stone is carried over");
    assert!(app.cpu.is_none());
    assert!(app.particles.is_empty(), "no particles are carried over");
    assert!(app.log.is_empty());
    assert!(app.game_over_at.is_none());
    assert!(app.display_outcome.is_none());
    assert!(!app.show_evaluation);
    assert!(app.evaluations.is_empty());
    assert!(!app.evaluation_pending);
    assert_eq!(app.result_trail, ResultTrail::Idle, "the result band is not carried over");
    assert!(app.result_images.borrow().is_empty(), "the result images are dropped");
    assert_eq!(app.selected_size, DEFAULT_BOARD_SIZE, "the record's board size is not carried over");
    assert_eq!(app.selected_rule, Rule::Freestyle, "the record's rule is not carried over");
    assert_eq!(app.first, Side::Human, "the record's first player is not carried over");
    assert_eq!(app.game.size, DEFAULT_BOARD_SIZE);
    assert!(app.game.history.is_empty());
}

/// タイトルの設定キーが効き，Enter で普通の対局（既定の盤・自由ルール・人間が先手）が始まること．
fn assert_title_starts_normal_game(app: &mut App) {
    let difficulty = app.difficulty;
    press(app, KeyCode::Char('d'));
    assert_ne!(app.difficulty, difficulty, "title keys work after leaving the replay");
    press(app, KeyCode::Char('d'));
    press(app, KeyCode::Char('d'));
    assert_eq!(app.difficulty, difficulty);
    press(app, KeyCode::Enter);
    assert!(matches!(app.mode, Mode::Normal));
    assert_eq!(app.screen, Screen::Playing);
    assert_eq!(app.game.size, DEFAULT_BOARD_SIZE);
    assert_eq!(app.game.rule, Rule::Freestyle);
    assert_eq!(app.game.first, Side::Human);
    assert_eq!(app.game.to_move, Side::Human);
    assert!(app.game.history.is_empty());
    assert!(app.human_can_act());
    assert_eq!(app.trail_perspective(), Side::Human);
    // 普通の対局として指せる（中央に置く）．
    press(app, KeyCode::Enter);
    assert_eq!(app.game.history.len(), 1);
    assert_eq!(
        app.game.history[0],
        (Side::Human, DEFAULT_BOARD_SIZE / 2 * DEFAULT_BOARD_SIZE + DEFAULT_BOARD_SIZE / 2)
    );
}

#[test]
fn t_in_the_middle_of_a_replay_returns_to_title_in_normal_mode() {
    for record in [small_cpu_first_record(), standard_rule_record()] {
        let mut app = App::new_replay(record, Duration::from_millis(1_500), true, false, Lang::Ja);
        press(&mut app, KeyCode::Char('e'));
        press(&mut app, KeyCode::Right);
        assert!(app.placement.is_some(), "the placing animation is running");
        assert_eq!(app.screen, Screen::Playing);

        press(&mut app, KeyCode::Char('t'));

        assert_left_replay_for_title(&app);
        assert_title_starts_normal_game(&mut app);
    }
}

#[test]
fn t_on_the_replay_result_returns_to_title_in_normal_mode() {
    for record in [small_cpu_first_record(), standard_rule_record()] {
        let mut app = App::new_replay(record, Duration::from_millis(1_500), true, false, Lang::En);
        press(&mut app, KeyCode::End);
        assert_eq!(app.screen, Screen::GameOver);
        assert_eq!(app.result_trail, ResultTrail::Solving, "the result started its estimate");

        press(&mut app, KeyCode::Char('t'));
        assert_left_replay_for_title(&app);
        // 抜けた後に古い計算の結果が届いても受け取らない．
        std::thread::sleep(Duration::from_millis(300));
        app.on_tick();
        assert_eq!(app.result_trail, ResultTrail::Idle);

        assert_title_starts_normal_game(&mut app);
    }
}

#[test]
fn t_after_the_estimate_arrived_drops_it() {
    let mut app = App::new_replay(small_cpu_first_record(), Duration::from_millis(1_500), true, false, Lang::En);
    press(&mut app, KeyCode::End);
    assert!(app.wait_for_result_trail(Duration::from_secs(30)));
    press(&mut app, KeyCode::Char('t'));
    assert_left_replay_for_title(&app);
}

#[test]
fn esc_and_q_still_quit_the_replay() {
    for quit in [KeyCode::Esc, KeyCode::Char('q')] {
        for end in [false, true] {
            let mut app = App::new_replay(small_cpu_first_record(), Duration::from_millis(1_500), true, false, Lang::En);
            if end {
                press(&mut app, KeyCode::End);
            }
            press(&mut app, quit);
            assert!(app.should_quit, "{quit:?} end={end}");
        }
    }
}

#[test]
fn g_and_capital_g_and_home_end_still_move_the_replay() {
    let record = record("black-wins-15.gmkrec");
    let mut app = App::new_replay(record.clone(), Duration::from_millis(1_500), true, false, Lang::En);
    press(&mut app, KeyCode::Char('G'));
    assert_eq!(app.screen, Screen::GameOver);
    press(&mut app, KeyCode::Char('g'));
    assert_eq!(app.replay().unwrap().position, 0);
    press(&mut app, KeyCode::End);
    assert_eq!(app.replay().unwrap().position, record.moves.len());
    press(&mut app, KeyCode::Home);
    assert_eq!(app.replay().unwrap().position, 0);
}

#[test]
fn the_estimate_runs_in_the_background_and_stale_results_are_dropped() {
    let record = record("black-wins-15.gmkrec");
    let mut app = App::new_replay(record.clone(), Duration::from_millis(1_500), true, false, Lang::En);
    press(&mut app, KeyCode::End);
    assert_eq!(app.result_trail, ResultTrail::Solving);
    assert_eq!(app.trail_request_count(), 1);
    // 最後の局面で `End` をもう一度押しても求め直さない．
    press(&mut app, KeyCode::End);
    assert_eq!(app.trail_request_count(), 1);

    // 位置を動かすと捨てる．届いた古い結果も受け取らない．
    press(&mut app, KeyCode::Left);
    assert_eq!(app.result_trail, ResultTrail::Idle);
    // 古い計算（15 手．debug でも 1 秒かからない）が終わって結果を送るまで待つ．
    std::thread::sleep(Duration::from_millis(1_500));
    app.on_tick();
    assert_eq!(app.result_trail, ResultTrail::Idle, "the stale estimate was dropped");

    // 最後の局面に戻ると求め直し，届いた値は今の対局のもの．
    press(&mut app, KeyCode::End);
    assert_eq!(app.result_trail, ResultTrail::Solving);
    assert_eq!(app.trail_request_count(), 2);
    assert!(app.wait_for_result_trail(Duration::from_secs(30)));
    let ResultTrail::Ready(trail) = &app.result_trail else {
        unreachable!();
    };
    assert_eq!(trail.moves, record.moves);
    assert_eq!(trail.size, record.size);
    assert_eq!(trail.rule, record.rule);
    assert_eq!(trail.perspective, Side::Human, "replays are seen from the first player");
    assert_eq!(trail.points.len(), record.moves.len());
    // 届いた後は求め直さない（毎フレームは計算しない）．
    let requests = app.trail_request_count();
    for _ in 0..5 {
        app.on_tick();
    }
    assert_eq!(app.trail_request_count(), requests);

    // CPU 先手の棋譜のリプレイは先手（CPU 側）から見る．
    let mut cpu_first = App::new_replay(small_cpu_first_record(), Duration::from_millis(1_500), true, false, Lang::En);
    assert_eq!(cpu_first.trail_perspective(), Side::Cpu);
    press(&mut cpu_first, KeyCode::End);
    assert!(cpu_first.wait_for_result_trail(Duration::from_secs(30)));
    let ResultTrail::Ready(trail) = &cpu_first.result_trail else {
        unreachable!();
    };
    assert_eq!(trail.perspective, Side::Cpu);
}

#[test]
fn a_new_game_drops_the_estimate_of_the_previous_one() {
    // 通常の対局は人間の側から見る．終局の画面で求め始め，新しい対局を始めると古い結果は届かない．
    let mut normal = App::new(9, Rule::Freestyle);
    normal.start();
    for cell in [0, 9, 1, 10, 2, 11, 3, 12, 4] {
        normal.game.play(cell).unwrap();
    }
    normal.screen = Screen::GameOver;
    normal.on_tick();
    assert_eq!(normal.result_trail, ResultTrail::Solving);
    assert_eq!(normal.trail_perspective(), Side::Human);
    press(&mut normal, KeyCode::Enter);
    assert_eq!(normal.screen, Screen::Playing);
    assert_eq!(normal.result_trail, ResultTrail::Idle);
    std::thread::sleep(Duration::from_millis(300));
    normal.on_tick();
    assert_eq!(normal.result_trail, ResultTrail::Idle);

    // タイトルへ戻っても同じ．
    for cell in [0, 9, 1, 10, 2, 11, 3, 12, 4] {
        normal.game.play(cell).unwrap();
    }
    normal.screen = Screen::GameOver;
    normal.on_tick();
    assert_eq!(normal.result_trail, ResultTrail::Solving);
    press(&mut normal, KeyCode::Char('t'));
    assert_eq!(normal.screen, Screen::Title);
    std::thread::sleep(Duration::from_millis(300));
    normal.on_tick();
    assert_eq!(normal.result_trail, ResultTrail::Idle);
}

#[test]
fn a_finished_normal_game_starts_the_estimate_once() {
    // 人が五を作り，着手のアニメーションが終わって終局の画面に移ると，帯の推定を一度だけ求め始める．
    let mut app = App::new(9, Rule::Freestyle);
    app.start();
    for cell in [0, 9, 1, 10, 2, 11, 3, 12] {
        app.game.play(cell).unwrap();
    }
    app.cursor = 4;
    assert!(app.human_can_act());
    press(&mut app, KeyCode::Enter);
    std::thread::sleep(rs_gomoku::app::PLACEMENT_ANIM + Duration::from_millis(20));
    app.on_tick();
    assert_eq!(app.screen, Screen::GameOver);
    assert_eq!(app.result_trail, ResultTrail::Solving);
    assert_eq!(app.trail_request_count(), 1);
    assert!(app.wait_for_result_trail(Duration::from_secs(30)));
    for _ in 0..5 {
        app.on_tick();
    }
    assert_eq!(app.trail_request_count(), 1);
    let ResultTrail::Ready(trail) = &app.result_trail else {
        unreachable!();
    };
    assert_eq!(trail.perspective, Side::Human);
    assert_eq!(trail.points.last().unwrap().value, rs_gomoku::search::Evaluation::Win(0));
}

#[test]
fn hint_requests_are_counted_per_game() {
    let mut app = App::new(15, Rule::Freestyle);
    app.start();
    assert!(app.human_can_act());
    press(&mut app, KeyCode::Char('h'));
    press(&mut app, KeyCode::Char('h'));
    assert_eq!(app.hints_used, 2);
    press(&mut app, KeyCode::Char('n'));
    assert_eq!(app.hints_used, 0);
}
