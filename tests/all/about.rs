//! About 画面: タイトルの `a` で開き，`Esc` / `a` / `q` で戻る．80×24 に収まる．

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};
use ratatui::text::Line;
use rs_gomoku::app::{App, Screen};
use rs_gomoku::build_info::short_version;
use rs_gomoku::game::Rule;
use rs_gomoku::i18n::{Lang, Msg};
use rs_gomoku::ui::{ABOUT_MIN_HEIGHT, ABOUT_MIN_WIDTH, minimum_terminal_size};

use super::ui_regression::render_at;

const ABOUT_MESSAGES: [Msg; 22] = [
    Msg::About,
    Msg::AboutDescription,
    Msg::AboutRules,
    Msg::AboutRulePlace,
    Msg::AboutRuleWin,
    Msg::AboutRuleOverline,
    Msg::AboutEvaluation,
    Msg::AboutEvalPanel,
    Msg::AboutEvalProved,
    Msg::AboutEvalScore,
    Msg::AboutDifficulty,
    Msg::AboutEasy,
    Msg::AboutNormal,
    Msg::AboutStrong,
    Msg::AboutControls,
    Msg::AboutControlPlay,
    Msg::AboutControlGame,
    Msg::AboutControlTitle,
    Msg::AboutVersion,
    Msg::AboutRepository,
    Msg::AboutBack,
    Msg::Quit,
];

fn press(app: &mut App, code: KeyCode) {
    app.on_key(KeyEvent::from(code));
}

fn about_app(lang: Lang) -> App {
    let mut app = App::new(15, Rule::Freestyle).with_lang(lang);
    press(&mut app, KeyCode::Char('a'));
    assert_eq!(app.screen, Screen::About);
    app
}

#[test]
fn about_opens_from_title_and_esc_a_q_return_without_quitting() {
    for back in [KeyCode::Esc, KeyCode::Char('a'), KeyCode::Char('q')] {
        let mut app = about_app(Lang::En);
        // About の中では他のキーで設定や画面が変わらない．
        for code in [
            KeyCode::Enter,
            KeyCode::Char(' '),
            KeyCode::Char('l'),
            KeyCode::Char('d'),
            KeyCode::Char('r'),
            KeyCode::Char('z'),
        ] {
            press(&mut app, code);
        }
        assert_eq!(app.screen, Screen::About);
        assert_eq!(app.lang, Lang::En);
        assert_eq!(app.selected_size, 15);
        assert_eq!(app.selected_rule, Rule::Freestyle);
        press(&mut app, back);
        assert_eq!(app.screen, Screen::Title, "{back:?}");
        assert!(!app.should_quit, "{back:?}");
    }
    let mut app = about_app(Lang::En);
    app.on_key(KeyEvent::new(KeyCode::Char('c'), KeyModifiers::CONTROL));
    assert!(app.should_quit);

    // タイトルの `q` は従来どおり終了する．
    let mut app = App::new(15, Rule::Freestyle);
    press(&mut app, KeyCode::Char('q'));
    assert!(app.should_quit);
}

#[test]
fn about_fits_in_80x24_in_both_languages() {
    for lang in [Lang::En, Lang::Ja] {
        let screen = render_at(&about_app(lang), ABOUT_MIN_WIDTH, ABOUT_MIN_HEIGHT);
        // 1 行に収まっている（折り返されていない）ことを，文言がそのまま見つかることで確かめる．
        for message in ABOUT_MESSAGES.into_iter().filter(|message| *message != Msg::Quit) {
            let expected = message.text(lang);
            assert!(screen.contains(expected), "{lang:?} missing {expected:?}:\n{screen}");
        }
        assert!(screen.contains("https://github.com/akitenkrad/rs-gomoku"), "{screen}");
        assert!(screen.contains(short_version()), "{screen}");
        for line in screen.lines() {
            assert!(Line::raw(line).width() <= usize::from(ABOUT_MIN_WIDTH), "{lang:?} {line:?}");
        }
        // 文言が右の縁を突き抜けていない（枠の行は縁で終わる）．
        for line in screen.lines().filter(|line| line.starts_with('│')) {
            assert!(line.ends_with('│'), "{lang:?} text runs over the frame: {line:?}");
        }
        assert!(!screen.contains("Resize the terminal"), "{screen}");
        assert!(!screen.contains("以上に広げてください"), "{screen}");
    }
}

#[test]
fn about_needs_only_80x24_even_for_the_largest_board() {
    let mut app = App::new(19, Rule::Freestyle);
    assert!(minimum_terminal_size(19, false).1 > ABOUT_MIN_HEIGHT);
    press(&mut app, KeyCode::Char('a'));
    let screen = render_at(&app, ABOUT_MIN_WIDTH, ABOUT_MIN_HEIGHT);
    assert!(screen.contains(Msg::AboutRules.text(Lang::En)), "{screen}");

    let small = render_at(&about_app(Lang::En), ABOUT_MIN_WIDTH - 1, ABOUT_MIN_HEIGHT);
    assert!(small.contains("at least 80x24"), "{small}");
}

#[test]
fn title_shows_about_key_and_version_at_bottom_right() {
    for size in [7, 9, 15, 19] {
        for lang in [Lang::En, Lang::Ja] {
            let app = App::new(size, Rule::Freestyle).with_lang(lang);
            let (width, height) = minimum_terminal_size(size, false);
            let screen = render_at(&app, width, height);
            assert!(screen.contains(Msg::About.text(lang)), "{screen}");
            let last = screen.lines().last().unwrap();
            assert!(last.ends_with(&format!("{} ", short_version())), "{last:?}");
        }
    }
}

#[test]
#[ignore]
fn dump_about_screens() {
    for lang in [Lang::En, Lang::Ja] {
        println!("=== {lang:?} About (80x24) ===");
        print!("{}", render_at(&about_app(lang), ABOUT_MIN_WIDTH, ABOUT_MIN_HEIGHT));
    }
}
