//! 画像を使うときの画面: 交点の格子とタイトルロゴの領域には文字を書かず，ラベル・枠線・盤のタイトルは文字のまま出す．
//!
//! 画素そのもののテストは `src/ui/board_image.rs`・`src/ui/title_image.rs` の単体テストにある．

use std::time::Instant;

use ratatui::Terminal;
use ratatui::backend::TestBackend;
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{KeyCode, KeyEvent};
use ratatui::layout::Rect;
use rs_gomoku::app::{App, Particle, Placement, Screen};
use rs_gomoku::game::{DEFAULT_BOARD_SIZE, MAX_BOARD_SIZE, MIN_BOARD_SIZE, Rule, Side};
use rs_gomoku::graphics::{CellPixels, GraphicsDetection, GraphicsMode, GraphicsReason};
use rs_gomoku::i18n::{Lang, Msg};
use rs_gomoku::search::Evaluation;
use rs_gomoku::ui::board_image::board_cells;
use rs_gomoku::ui::{draw, minimum_terminal_size, result_area};

use super::ui_regression::{BASELINE_HEIGHT, BASELINE_WIDTH, baseline_screens, render_at as render_text};

/// 文字の描画で交点の格子に書く字．
const BOARD_GLYPHS: [&str; 14] = ["┌", "┐", "└", "┘", "┬", "┴", "├", "┤", "┼", "─", "●", "◇", "◆", "·"];

fn graphics_on(app: &mut App) {
    app.set_graphics_detection(GraphicsDetection {
        mode: GraphicsMode::Kitty,
        cell_pixels: Some(CellPixels::new(9, 20)),
        reason: GraphicsReason::QueryUnavailable,
    });
}

fn render_buffer(app: &App, width: u16, height: u16) -> Buffer {
    let mut terminal = Terminal::new(TestBackend::new(width, height)).unwrap();
    terminal.draw(|frame| draw(frame, app)).unwrap();
    terminal.backend().buffer().clone()
}

/// 盤の枠（文字の描画と同じ計算．`app_ui.rs` の `board_rect` と同じ）．
fn board_frame(width: u16, height: u16, size: usize) -> Rect {
    let area = Rect::new(0, 3, width - 34, height - 7);
    let (w, h) = (size as u16 * 3 + 5, size as u16 + 3);
    Rect::new(area.x + (area.width - w) / 2, area.y + (area.height - h) / 2, w, h)
}

/// 交点の格子の画像の領域: 行ラベルの右から（列のラベルの真下に交点の中心が来る），ラベルの行の下から．
fn image_rect(width: u16, height: u16, size: usize) -> Rect {
    let board = board_frame(width, height, size);
    let (columns, rows) = board_cells(size);
    Rect::new(board.x + 3, board.y + 2, columns, rows)
}

/// 領域の中で，文字の格子・石・印を持つセルの数．
fn text_board_cells(buffer: &Buffer, rect: Rect) -> usize {
    (rect.y..rect.bottom())
        .flat_map(|y| (rect.x..rect.right()).map(move |x| (x, y)))
        .filter(|&(x, y)| BOARD_GLYPHS.contains(&buffer[(x, y)].symbol()))
        .count()
}

/// 領域の外のセルの字がすべて同じか．
fn same_outside(image: &Buffer, text: &Buffer, rect: Rect) -> Result<(), String> {
    same_outside_all(image, text, &[rect])
}

/// どの領域にも入らないセルの字がすべて同じか．
fn same_outside_all(image: &Buffer, text: &Buffer, rects: &[Rect]) -> Result<(), String> {
    let area = text.area;
    for y in 0..area.height {
        for x in 0..area.width {
            if rects.iter().any(|rect| rect.contains((x, y).into())) {
                continue;
            }
            if image[(x, y)].symbol() != text[(x, y)].symbol() {
                return Err(format!("({x}, {y}): {:?} != {:?}", image[(x, y)].symbol(), text[(x, y)].symbol()));
            }
        }
    }
    Ok(())
}

fn playing_app(size: usize, lang: Lang) -> App {
    let mut app = App::new(size, Rule::Freestyle).with_lang(lang);
    app.first = Side::Human;
    app.start();
    let middle = (size / 2) * size + size / 2;
    for cell in [middle, middle + 1, middle - size, middle + size] {
        let side = app.game.to_move;
        let stone = app.game.stone_for(side);
        app.game.play(cell).unwrap();
        app.log.push((side, stone, cell));
    }
    app.cursor = middle - 1;
    app.hint_cells = vec![middle - 1];
    app.show_evaluation = true;
    app.evaluations = vec![(middle + 2, Evaluation::Score(120)), (middle - 2, Evaluation::Loss(3))];
    assert!(app.human_can_act());
    app
}

#[test]
fn baseline_board_image_area() {
    assert_eq!(image_rect(BASELINE_WIDTH, BASELINE_HEIGHT, DEFAULT_BOARD_SIZE), Rect::new(6, 6, 45, 15));
}

#[test]
fn board_grid_is_an_image_with_text_labels_frame_and_title() {
    for size in [MIN_BOARD_SIZE, DEFAULT_BOARD_SIZE, MAX_BOARD_SIZE] {
        let (width, height) = minimum_terminal_size(size, true);
        for (width, height) in [(width, height), (width + 13, height + 3)] {
            for lang in [Lang::En, Lang::Ja] {
                let mut app = playing_app(size, lang);
                let rect = image_rect(width, height, size);
                let text = render_buffer(&app, width, height);
                assert!(text_board_cells(&text, rect) > 0, "{size} {lang:?}");
                assert!(app.board_images.borrow().is_empty(), "image built without graphics");

                graphics_on(&mut app);
                let image = render_buffer(&app, width, height);
                assert_eq!(text_board_cells(&image, rect), 0, "{size} {lang:?}: text grid under the board image");
                // ラベル・枠線・盤のタイトル・右の欄は文字の描画と同じ．
                same_outside(&image, &text, rect).unwrap_or_else(|error| panic!("{size} {lang:?} {width}x{height}: {error}"));
                let board = board_frame(width, height, size);
                assert_eq!(
                    image[(rect.x + 1, rect.y - 1)].symbol(),
                    "a",
                    "{size} {lang:?} column label above the first point"
                );
                assert_eq!(image[(board.x + 2, rect.y)].symbol(), "1", "{size} {lang:?} row label");
                assert_eq!(image[(board.x, board.y)].symbol(), "╭", "{size} {lang:?} frame");
                assert_eq!(app.board_images.borrow().build_count(), 1);
                render_buffer(&app, width, height);
                assert_eq!(app.board_images.borrow().build_count(), 1, "the same board was rebuilt");

                // 選択を動かすと作り直す．
                app.on_key(KeyEvent::from(KeyCode::Right));
                render_buffer(&app, width, height);
                assert_eq!(app.board_images.borrow().build_count(), 2);
            }
        }
    }
}

#[test]
fn baseline_screens_without_images_are_unchanged_and_with_images_keep_the_text_outside() {
    for lang in [Lang::En, Lang::Ja] {
        for (name, mut app) in baseline_screens(lang) {
            if name == "title" {
                continue;
            }
            let text = render_buffer(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
            graphics_on(&mut app);
            let image = render_buffer(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
            let rect = image_rect(BASELINE_WIDTH, BASELINE_HEIGHT, DEFAULT_BOARD_SIZE);
            assert_eq!(text_board_cells(&image, rect), 0, "{lang:?} {name}");
            // 終局の結果の枠（右の列全体）は縮図と帯の画像を置くので，文字の描画と比べるのは枠の外だけ．
            let result = if name == "game_over" {
                result_area(Rect::new(0, 0, BASELINE_WIDTH, BASELINE_HEIGHT))
            } else {
                Rect::default()
            };
            same_outside_all(&image, &text, &[rect, result]).unwrap_or_else(|error| panic!("{lang:?} {name}: {error}"));
            assert_eq!(app.board_images.borrow().build_count(), 1, "{lang:?} {name}");
        }
    }
}

#[test]
fn placing_stone_and_particles_stay_off_the_board_image() {
    let size = DEFAULT_BOARD_SIZE;
    let (width, height) = (BASELINE_WIDTH, BASELINE_HEIGHT);
    let mut app = playing_app(size, Lang::En);
    graphics_on(&mut app);
    let cell = 3 * size + 3;
    app.game.play(cell).unwrap();
    app.placement = Some(Placement {
        cell,
        stone: app.game.stone_at(cell).unwrap(),
        by: Side::Human,
        started: Instant::now(),
    });
    let rect = image_rect(width, height, size);
    // 画像の領域の中と外に 1 つずつ紙吹雪を置く．
    for (x, y) in [(rect.x + 4, rect.y + 2), (1, rect.y + 2)] {
        app.particles.push(Particle {
            x: (f32::from(x) + 0.5) / f32::from(width),
            y: (f32::from(y) + 0.5) / f32::from(height),
            vx: 0.0,
            vy: 0.0,
            glyph: '*',
            color: (120, 200, 255),
        });
    }
    let buffer = render_buffer(&app, width, height);
    assert_eq!(text_board_cells(&buffer, rect), 0, "text drawn on the board image");
    assert_ne!(buffer[(rect.x + 4, rect.y + 2)].symbol(), "*", "particle drawn on the image");
    assert_eq!(buffer[(1, rect.y + 2)].symbol(), "*", "particle outside the image is missing");
    assert_eq!(app.board_images.borrow().build_count(), 1);
}

#[test]
fn game_over_does_not_flash_and_replay_draws_the_board_as_an_image() {
    for lang in [Lang::En, Lang::Ja] {
        let [_, _, (_, mut game_over), (_, mut replay)] = baseline_screens(lang);
        assert_eq!(game_over.screen, Screen::GameOver);
        let rect = image_rect(BASELINE_WIDTH, BASELINE_HEIGHT, DEFAULT_BOARD_SIZE);
        let text = render_text(&game_over, BASELINE_WIDTH, BASELINE_HEIGHT);
        assert!(text.contains(Msg::HumanWins.text(lang)), "{text}");
        let text_buffer = render_buffer(&game_over, BASELINE_WIDTH, BASELINE_HEIGHT);
        graphics_on(&mut game_over);
        for frame in [0, 4, 8, 12, 16] {
            game_over.frame = frame;
            let buffer = render_buffer(&game_over, BASELINE_WIDTH, BASELINE_HEIGHT);
            assert_eq!(text_board_cells(&buffer, rect), 0, "{lang:?}");
        }
        assert_eq!(game_over.board_images.borrow().build_count(), 1, "the winning line must not flash");
        // 盤と結果の枠の外は文字の描画と同じ．結果の枠の見出しは画像を使っても文字で出る．
        game_over.frame = 0;
        let buffer = render_buffer(&game_over, BASELINE_WIDTH, BASELINE_HEIGHT);
        let result = result_area(Rect::new(0, 0, BASELINE_WIDTH, BASELINE_HEIGHT));
        same_outside_all(&buffer, &text_buffer, &[rect, result]).unwrap_or_else(|error| panic!("{lang:?}: {error}"));
        assert!(render_text(&game_over, BASELINE_WIDTH, BASELINE_HEIGHT).contains(Msg::HumanWins.text(lang)));

        graphics_on(&mut replay);
        let buffer = render_buffer(&replay, BASELINE_WIDTH, BASELINE_HEIGHT);
        assert_eq!(text_board_cells(&buffer, rect), 0, "{lang:?} replay");
        assert_eq!(replay.board_images.borrow().build_count(), 1);
    }
}

#[test]
fn title_logo_is_an_image_and_falls_back_to_text_without_graphics() {
    for lang in [Lang::En, Lang::Ja] {
        let mut app = App::new(DEFAULT_BOARD_SIZE, Rule::Freestyle).with_lang(lang);
        let text = render_text(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
        let logo_row = text.lines().position(|line| line.contains("rs-gomoku")).expect("text logo") - 1;
        assert!(text.lines().nth(logo_row).unwrap().contains("● ○ ● ○ ●"));
        let text_buffer = render_buffer(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
        graphics_on(&mut app);
        let buffer = render_buffer(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
        for row in logo_row..logo_row + 2 {
            let line = (0..BASELINE_WIDTH)
                .map(|x| buffer[(x, row as u16)].symbol().to_string())
                .collect::<String>();
            assert!(
                !line.contains("rs-gomoku") && !line.contains('●'),
                "{lang:?} text logo under the image: {line}"
            );
        }
        // ロゴの 2 行の外（副題を含む）は文字の描画と同じ．
        let logo = Rect::new(0, logo_row as u16, BASELINE_WIDTH, 2);
        same_outside(&buffer, &text_buffer, logo).unwrap_or_else(|error| panic!("{lang:?}: {error}"));
        // 副題の行は文字のまま（上で文字の描画と同じことを確かめた行）．
        assert!(
            text.lines().nth(logo_row + 2).unwrap().contains(Msg::TitleSubtitle.text(lang)),
            "{lang:?}"
        );
        assert_eq!(app.title_images.borrow().build_count(), 1);
        app.frame = 18;
        render_buffer(&app, BASELINE_WIDTH, BASELINE_HEIGHT);
        assert_eq!(app.title_images.borrow().build_count(), 1, "the logo was rebuilt");
    }
}
