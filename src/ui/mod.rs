//! ratatui による五目盤，状態パネル，アニメーションの描画．
//!
//! 端末が画像を出せるときは，盤の交点の格子（[`board_image`]）とタイトルロゴ（[`title_image`]）を画像で描く．
//! 画像を使わないとき（`--graphics off`・テストの `TestBackend`）は文字で描く．

pub mod board_image;
pub mod result_image;
pub mod title_image;

use ratatui::{
    Frame,
    buffer::Buffer,
    layout::{Alignment, Constraint, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, BorderType, Clear, Paragraph, Wrap},
};
use term_graphics::image_cache::{ImageRegions, place_image};

use crate::analysis::{TrailPoint, blunder_counts};
use crate::app::{App, ResultTrail, Screen};
use crate::build_info;
use crate::game::{Outcome, Side, Stone, cell_name};
use crate::i18n::{Lang, Msg};
use crate::search::Evaluation;

pub type Rgb = (u8, u8, u8);

pub const BG: Rgb = (15, 17, 24);
pub const BOARD_BG: Rgb = (210, 170, 109);
pub const GRID: Rgb = (91, 61, 35);
const BOARD_LABEL: Rgb = (69, 47, 30);
const BOARD_ACCENT: Rgb = (24, 70, 140);
const BOARD_HINT: Rgb = (14, 92, 63);
const BOARD_DANGER: Rgb = (143, 35, 47);
const DIM: Rgb = (120, 124, 142);
const TEXT: Rgb = (229, 229, 238);
const ACCENT: Rgb = (120, 190, 245);
const PURPLE: Rgb = (146, 132, 245);
const TEAL: Rgb = (56, 190, 152);
pub const DANGER: Rgb = (245, 92, 111);

fn c(rgb: Rgb) -> Color {
    Color::Rgb(rgb.0, rgb.1, rgb.2)
}

fn fg(rgb: Rgb) -> Style {
    Style::new().fg(c(rgb))
}

fn shade(rgb: Rgb, amount: i16) -> Rgb {
    let shift = |value: u8| (i16::from(value) + amount).clamp(0, 255) as u8;
    (shift(rgb.0), shift(rgb.1), shift(rgb.2))
}

fn centered(area: Rect, width: u16, height: u16) -> Rect {
    let width = width.min(area.width);
    let height = height.min(area.height);
    Rect::new(
        area.x + area.width.saturating_sub(width) / 2,
        area.y + area.height.saturating_sub(height) / 2,
        width,
        height,
    )
}

fn panel(title: &str) -> Block<'_> {
    Block::bordered()
        .border_type(BorderType::Rounded)
        .border_style(fg(DIM))
        .title(Span::styled(title, fg(TEXT).add_modifier(Modifier::BOLD)))
}

fn key(label: &str) -> Span<'static> {
    Span::styled(format!(" {label} "), Style::new().fg(c(BG)).bg(c(ACCENT)).add_modifier(Modifier::BOLD))
}

/// About 画面は盤の大きさによらず 80×24 で読めるようにする．
pub const ABOUT_MIN_WIDTH: u16 = 80;
/// About 画面の最小端末高．
pub const ABOUT_MIN_HEIGHT: u16 = 24;

/// 盤サイズごとの描画に必要な最小端末サイズを返す．
pub fn minimum_terminal_size(size: usize, evaluation: bool) -> (u16, u16) {
    let content_height = size as u16 + 12;
    let panel_height = if evaluation { 27 } else { 24 };
    ((size as u16) * 3 + 42, content_height.max(panel_height))
}

pub fn draw(frame: &mut Frame, app: &App) {
    let area = frame.area();
    frame.render_widget(Block::new().style(Style::new().bg(c(BG)).fg(c(TEXT))), area);
    let (minimum_width, minimum_height) = if app.screen == Screen::About {
        (ABOUT_MIN_WIDTH, ABOUT_MIN_HEIGHT)
    } else {
        minimum_terminal_size(app.game.size, app.show_evaluation)
    };
    if area.width < minimum_width || area.height < minimum_height {
        let message = app.lang.resize(minimum_width, minimum_height, area.width, area.height);
        frame.render_widget(Paragraph::new(message).alignment(Alignment::Center), centered(area, area.width, 1));
        return;
    }

    let image_area = match app.screen {
        Screen::Title => draw_title(frame, app, area),
        Screen::About => {
            draw_about(frame, app, area);
            None
        }
        Screen::Playing | Screen::GameOver => draw_game(frame, app, area),
    };
    draw_particles(frame.buffer_mut(), app, area, &ImageRegions::from(image_area));
    if app.screen == Screen::GameOver {
        // 結果の枠は右の列全体に置き，盤（画像）とは重ならない．
        draw_result(frame, app, result_area(area));
    }
}

/// 画像を使えるか（画像方式が決まっていて，1 セルの画素数が分かっている）．
fn graphics_enabled(app: &App) -> bool {
    app.graphics.mode != crate::graphics::GraphicsMode::Off && app.graphics.cell_pixels.is_some()
}

/// タイトル画面を描く．ロゴを画像で描いたときはその領域を返す．
fn draw_title(frame: &mut Frame, app: &App, area: Rect) -> Option<Rect> {
    let logo_area = Rect::new(area.x, area.y, area.width, 9.min(area.height));
    let logo_text = centered(logo_area, 70, 5);
    // 文字のロゴの 2 行（石の行と `rs-gomoku` の行）．画像を置けるときはここに置く．
    let logo_rows = Rect::new(area.x, logo_text.y, area.width, 2.min(logo_text.height));
    let logo_image = draw_title_image(frame, app, logo_rows);
    if logo_image.is_some() {
        let subtitle = Rect::new(logo_text.x, logo_text.y + 2, logo_text.width, logo_text.height.saturating_sub(2).min(1));
        frame.render_widget(
            Paragraph::new(Line::styled(Msg::TitleSubtitle.text(app.lang), fg(DIM))).alignment(Alignment::Center),
            subtitle,
        );
    } else {
        let logo = vec![
            Line::styled("● ○ ● ○ ●", fg(TEAL).add_modifier(Modifier::BOLD)),
            Line::styled("rs-gomoku", fg(ACCENT).add_modifier(Modifier::BOLD)),
            Line::styled(Msg::TitleSubtitle.text(app.lang), fg(DIM)),
        ];
        frame.render_widget(Paragraph::new(logo).alignment(Alignment::Center), logo_text);
    }

    let first = app.lang.first_player(app.first.label(app.lang), Stone::Black.label(app.lang));
    let rows = vec![
        setting_row("Enter", Msg::StartGame.text(app.lang), ""),
        setting_row("d", Msg::Difficulty.text(app.lang), app.difficulty.label(app.lang)),
        setting_row("f", Msg::First.text(app.lang), &first),
        setting_row("r", Msg::Rule.text(app.lang), app.selected_rule.label(app.lang)),
        setting_row("z", Msg::BoardSize.text(app.lang), &app.lang.board_size(app.selected_size)),
        setting_row("l", Msg::Language.text(app.lang), app.lang.label()),
        Line::from(vec![
            Span::raw("  "),
            key("q"),
            Span::styled(format!("  {:<12} ", Msg::Quit.text(app.lang)), fg(DIM)),
            key("a"),
            Span::styled(format!("  {}", Msg::About.text(app.lang)), fg(DIM)),
        ]),
    ];
    let menu = Rect::new(area.x + area.width.saturating_sub(58) / 2, area.y + 8, 58, 11);
    frame.render_widget(
        Paragraph::new(rows).block(panel(&format!(" {} ", Msg::Settings.text(app.lang))).padding(ratatui::widgets::Padding::vertical(1))),
        menu,
    );
    if (app.frame / 18).is_multiple_of(2) {
        frame.render_widget(
            Paragraph::new(Span::styled(Msg::StartPrompt.text(app.lang), fg(ACCENT).add_modifier(Modifier::BOLD))).alignment(Alignment::Center),
            Rect::new(area.x, menu.bottom() + 1, area.width, 1),
        );
    }
    frame.render_widget(
        Paragraph::new(Span::styled(build_info::short_version(), fg(DIM))).alignment(Alignment::Right),
        Rect::new(area.x, area.bottom().saturating_sub(1), area.width.saturating_sub(1), 1),
    );
    logo_image
}

/// タイトルロゴを画像で置く．画像を使えないときやロゴの領域が足りないときは何もせず `None` を返す（文字のロゴで描く）．
fn draw_title_image(frame: &mut Frame, app: &App, logo: Rect) -> Option<Rect> {
    if !graphics_enabled(app) {
        return None;
    }
    let rect = title_image::logo_area(logo)?;
    let mut cache = app.title_images.borrow_mut();
    let protocol = cache.protocol(&app.graphics, rect.width, rect.height)?;
    Some(place_image(frame.buffer_mut(), protocol, rect))
}

fn draw_about(frame: &mut Frame, app: &App, area: Rect) {
    let heading = |message: Msg| Line::styled(message.text(app.lang), fg(ACCENT).add_modifier(Modifier::BOLD));
    let text = |message: Msg| Line::styled(format!("  {}", message.text(app.lang)), fg(TEXT));
    let lines = vec![
        Line::styled(Msg::AboutDescription.text(app.lang), fg(TEXT).add_modifier(Modifier::BOLD)),
        Line::raw(""),
        heading(Msg::AboutRules),
        text(Msg::AboutRulePlace),
        text(Msg::AboutRuleWin),
        text(Msg::AboutRuleOverline),
        heading(Msg::AboutEvaluation),
        text(Msg::AboutEvalPanel),
        text(Msg::AboutEvalProved),
        text(Msg::AboutEvalScore),
        heading(Msg::AboutDifficulty),
        text(Msg::AboutEasy),
        text(Msg::AboutNormal),
        text(Msg::AboutStrong),
        heading(Msg::AboutControls),
        text(Msg::AboutControlPlay),
        text(Msg::AboutControlGame),
        text(Msg::AboutControlTitle),
        Line::raw(""),
        Line::from(vec![
            Span::styled(format!("{}: ", Msg::AboutVersion.text(app.lang)), fg(DIM)),
            Span::styled(build_info::short_version(), fg(TEXT)),
        ]),
        Line::from(vec![
            Span::styled(format!("{}: ", Msg::AboutRepository.text(app.lang)), fg(DIM)),
            Span::styled(env!("CARGO_PKG_REPOSITORY"), fg(TEXT)),
        ]),
    ];
    let title = format!(" {} ", Msg::About.text(app.lang));
    let block = panel(&title);
    let inner = block.inner(area);
    frame.render_widget(block, area);
    let [content, footer] = Layout::vertical([Constraint::Fill(1), Constraint::Length(1)]).areas(inner);
    frame.render_widget(Paragraph::new(lines).wrap(Wrap { trim: false }), content);
    frame.render_widget(
        Paragraph::new(Span::styled(Msg::AboutBack.text(app.lang), fg(ACCENT))).alignment(Alignment::Center),
        footer,
    );
}

fn setting_row(button: &str, label: &str, value: &str) -> Line<'static> {
    Line::from(vec![
        Span::raw("  "),
        key(button),
        Span::styled(format!("  {label:<12}"), fg(DIM)),
        Span::styled(value.to_string(), fg(TEXT).add_modifier(Modifier::BOLD)),
    ])
}

/// 対局画面を描く．盤を画像で描いたときはその領域を返す．
fn draw_game(frame: &mut Frame, app: &App, area: Rect) -> Option<Rect> {
    let (status, board, side, help) = game_layout(area);
    draw_status(frame, app, status);
    let board_image = draw_board(frame, app, board);
    // 終局中は右の列全体を結果の枠に使うので，情報・戦績・手の記録は出さない．
    if app.screen != Screen::GameOver {
        draw_side(frame, app, side);
    }
    draw_help(frame, app, help);
    board_image
}

/// 対局画面の配置: 状態の行，盤，右の列，操作の行．
fn game_layout(area: Rect) -> (Rect, Rect, Rect, Rect) {
    let [status, middle, help] = Layout::vertical([Constraint::Length(3), Constraint::Fill(1), Constraint::Length(4)]).areas(area);
    let [board, side] = Layout::horizontal([Constraint::Fill(1), Constraint::Length(34)]).areas(middle);
    (status, board, side, help)
}

/// 終局の結果の枠の領域（右の列全体）．
pub fn result_area(area: Rect) -> Rect {
    let (_, _, side, _) = game_layout(area);
    side
}

fn draw_status(frame: &mut Frame, app: &App, area: Rect) {
    let mut spans = vec![Span::styled(" GOMOKU ", Style::new().fg(c(BG)).bg(c(TEAL)).add_modifier(Modifier::BOLD))];
    if let Some(replay) = app.replay() {
        let state = if replay.position == replay.record.moves.len() {
            Msg::Finished
        } else if replay.paused {
            Msg::Paused
        } else {
            Msg::Playing
        };
        spans.extend([
            Span::styled(format!("  {}", state.text(app.lang)), fg(ACCENT)),
            Span::styled(
                format!("  {}", app.lang.replay_progress(replay.position, replay.record.moves.len())),
                fg(TEXT),
            ),
            Span::styled(format!("  {}ms", replay.interval.as_millis()), fg(DIM)),
        ]);
    } else {
        let stone = app.game.stone_for(app.game.to_move);
        spans.extend([
            Span::styled(format!("  {} ", Msg::Turn.text(app.lang)), fg(DIM)),
            Span::styled(
                format!("{} {}", app.side_name(app.game.to_move), stone.label(app.lang)),
                fg(panel_stone_label_color(stone)).add_modifier(Modifier::BOLD),
            ),
            Span::styled(
                format!("  {}", app.lang.board_rule(app.game.size, app.game.rule.label(app.lang))),
                fg(TEXT),
            ),
            Span::styled(format!("  {}", app.lang.moves_count(app.game.history.len())), fg(DIM)),
        ]);
    }
    frame.render_widget(Paragraph::new(Line::from(spans)).block(panel("")), area);
}

/// 盤を描く．交点の格子を画像で描いたときはその領域を返す（ラベル・枠線・タイトルは文字のまま）．
fn draw_board(frame: &mut Frame, app: &App, area: Rect) -> Option<Rect> {
    let board_width = app.game.size as u16 * 3 + 5;
    let board_height = app.game.size as u16 + 3;
    let board = centered(area, board_width, board_height);
    let title = format!(" {} ", Msg::Board.text(app.lang));
    frame.render_widget(
        Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(fg(GRID))
            .title(Span::styled(title, fg(BOARD_LABEL).add_modifier(Modifier::BOLD)))
            .style(Style::new().bg(c(BOARD_BG))),
        board,
    );
    let buffer = frame.buffer_mut();
    let origin_x = board.x + 4;
    let origin_y = board.y + 2;

    for column in 0..app.game.size {
        let label = char::from(b'a' + column as u8).to_string();
        buffer.set_string(origin_x + column as u16 * 3, board.y + 1, label, fg(BOARD_LABEL));
    }
    for row in 0..app.game.size {
        buffer.set_string(board.x + 1, origin_y + row as u16, format!("{:>2}", row + 1), fg(BOARD_LABEL));
    }

    let image = draw_board_image(frame, app, board, origin_x, origin_y);
    if image.is_none() {
        draw_board_text(frame.buffer_mut(), app, origin_x, origin_y);
    }
    image
}

/// 交点の格子を画像で置く．画像を使えないときや枠の中に収まらないときは何もせず `None` を返す（文字で描く）．
fn draw_board_image(frame: &mut Frame, app: &App, board: Rect, origin_x: u16, origin_y: u16) -> Option<Rect> {
    if !graphics_enabled(app) {
        return None;
    }
    let rect = board_image::image_rect(origin_x, origin_y, app.game.size);
    // 枠線の内側（ラベルの右・下）に収まらないときは文字で描く．
    let inner = Rect::new(board.x + 3, board.y + 2, board.width.saturating_sub(4), board.height.saturating_sub(3));
    if rect.x < inner.x || rect.right() > inner.right() || rect.y < inner.y || rect.bottom() > inner.bottom() {
        return None;
    }
    let scene = board_image::BoardScene::from_app(app);
    let mut cache = app.board_images.borrow_mut();
    let protocol = cache.protocol(&app.graphics, &scene)?;
    Some(place_image(frame.buffer_mut(), protocol, rect))
}

/// 文字で交点の格子と石・印を描く．
fn draw_board_text(buffer: &mut Buffer, app: &App, origin_x: u16, origin_y: u16) {
    for row in 0..app.game.size {
        for column in 0..app.game.size {
            let x = origin_x + column as u16 * 3;
            let y = origin_y + row as u16;
            let grid = match (row == 0, row + 1 == app.game.size, column == 0, column + 1 == app.game.size) {
                (true, _, true, _) => '┌',
                (true, _, _, true) => '┐',
                (_, true, true, _) => '└',
                (_, true, _, true) => '┘',
                (true, _, _, _) => '┬',
                (_, true, _, _) => '┴',
                (_, _, true, _) => '├',
                (_, _, _, true) => '┤',
                _ => '┼',
            };
            buffer[(x, y)].set_char(grid).set_fg(c(GRID)).set_bg(c(BOARD_BG));
            if column + 1 < app.game.size {
                buffer[(x + 1, y)].set_char('─').set_fg(c(GRID)).set_bg(c(BOARD_BG));
                buffer[(x + 2, y)].set_char('─').set_fg(c(GRID)).set_bg(c(BOARD_BG));
            }
        }
    }

    let outcome = app.display_outcome.clone().or_else(|| app.game.outcome());
    let winning = match outcome.as_ref() {
        Some(Outcome::Win { cells, .. }) => Some(cells.as_slice()),
        _ => None,
    };
    let last_move = app.game.history.last().map(|&(_, cell)| cell);
    for cell in 0..app.game.board.len() {
        let x = origin_x + (cell % app.game.size) as u16 * 3;
        let y = origin_y + (cell / app.game.size) as u16;
        let selected = cell == app.cursor && (app.human_can_act() || app.cpu.is_some());
        let hinted = app.hint_cells.contains(&cell);
        let flashing = winning.is_some_and(|cells| cells.contains(&cell)) && (app.frame / 8).is_multiple_of(2);
        if let Some(stone) = app.game.board[cell] {
            let progress = app
                .placement
                .as_ref()
                .filter(|placement| placement.cell == cell)
                .map_or(1.0, crate::app::Placement::progress);
            draw_stone(buffer, x, y, stone, progress, flashing || selected, last_move == Some(cell));
        } else if selected || hinted {
            let color = if hinted { BOARD_HINT } else { BOARD_ACCENT };
            buffer[(x, y)].set_char('◇').set_fg(c(color)).set_bg(c(BOARD_BG));
        } else if app.show_evaluation
            && let Some((_, evaluation)) = app.evaluations.iter().find(|(candidate, _)| *candidate == cell)
        {
            buffer[(x, y)]
                .set_char('◆')
                .set_fg(c(board_evaluation_color(*evaluation)))
                .set_bg(c(BOARD_BG));
        }
    }
}

fn draw_stone(buffer: &mut Buffer, x: u16, y: u16, stone: Stone, progress: f32, emphasized: bool, last_move: bool) {
    let mut style = fg(if emphasized { BOARD_DANGER } else { stone_color(stone) });
    if emphasized {
        style = style.add_modifier(Modifier::BOLD);
    }
    if last_move {
        style = style.add_modifier(Modifier::UNDERLINED);
    }
    if progress < 0.25 {
        buffer[(x, y)].set_char('·').set_style(style).set_bg(c(BOARD_BG));
        return;
    }
    buffer[(x, y)].set_char('●').set_style(style).set_bg(c(BOARD_BG));
}

pub fn stone_color(stone: Stone) -> Rgb {
    match stone {
        Stone::Black => (20, 20, 20),
        Stone::White => (244, 241, 232),
    }
}

fn panel_stone_label_color(stone: Stone) -> Rgb {
    match stone {
        Stone::Black => (205, 208, 218),
        Stone::White => stone_color(stone),
    }
}

fn board_evaluation_color(evaluation: Evaluation) -> Rgb {
    match evaluation {
        Evaluation::Win(_) => BOARD_HINT,
        Evaluation::Loss(_) => BOARD_DANGER,
        Evaluation::Score(score) if score >= 0 => shade(BOARD_HINT, -8),
        Evaluation::Score(_) => shade(BOARD_DANGER, -8),
    }
}

fn evaluation_color(evaluation: Evaluation) -> Rgb {
    match evaluation {
        Evaluation::Win(_) => TEAL,
        Evaluation::Loss(_) => DANGER,
        Evaluation::Score(score) if score >= 0 => shade(TEAL, -20),
        Evaluation::Score(_) => shade(DANGER, -20),
    }
}

fn evaluation_text(evaluation: Evaluation, lang: Lang) -> String {
    match evaluation {
        Evaluation::Win(turns) => lang.evaluation(Msg::EvalWin, turns),
        Evaluation::Loss(turns) => lang.evaluation(Msg::EvalLoss, turns),
        Evaluation::Score(score) if score >= 0 => format!("+{score}"),
        Evaluation::Score(score) => score.to_string(),
    }
}

fn draw_side(frame: &mut Frame, app: &App, area: Rect) {
    let replay = app.replay().is_some();
    let [state, evaluation, stats, log] = Layout::vertical([
        Constraint::Length(7),
        Constraint::Length(if app.show_evaluation { 8 } else { 0 }),
        Constraint::Length(if replay { 0 } else { 5 }),
        Constraint::Fill(1),
    ])
    .areas(area);
    let state_lines = if app.replay().is_some() {
        let human_stone = app.game.stone_for(Side::Human);
        let cpu_stone = app.game.stone_for(Side::Cpu);
        vec![
            Line::from(vec![
                Span::styled(format!(" {} ", Msg::Rule.text(app.lang)), fg(DIM)),
                Span::styled(app.game.rule.label(app.lang), fg(TEXT)),
            ]),
            Line::from(vec![
                Span::styled(format!(" {} ", Msg::Board.text(app.lang)), fg(DIM)),
                Span::styled(app.lang.board_size(app.game.size), fg(TEXT)),
            ]),
            Line::from(vec![
                Span::styled(format!(" {} ", app.side_name(Side::Human)), fg(DIM)),
                Span::styled(human_stone.label(app.lang), fg(panel_stone_label_color(human_stone))),
            ]),
            Line::from(vec![
                Span::styled(format!(" {} ", app.side_name(Side::Cpu)), fg(DIM)),
                Span::styled(cpu_stone.label(app.lang), fg(panel_stone_label_color(cpu_stone))),
            ]),
            Line::styled(format!(" {}", app.message), fg(ACCENT)),
        ]
    } else {
        vec![
            Line::from(vec![
                Span::styled(format!(" {} ", Msg::Difficulty.text(app.lang)), fg(DIM)),
                Span::styled(app.difficulty.label(app.lang), fg(TEXT)),
            ]),
            Line::from(vec![
                Span::styled(format!(" {} ", Msg::Rule.text(app.lang)), fg(DIM)),
                Span::styled(app.game.rule.label(app.lang), fg(TEXT)),
            ]),
            Line::from(vec![
                Span::styled(format!(" {} ", Msg::Board.text(app.lang)), fg(DIM)),
                Span::styled(app.lang.board_size(app.game.size), fg(TEXT)),
            ]),
            Line::from(vec![
                Span::styled(format!(" {} ", app.lang.default_human_name()), fg(DIM)),
                Span::styled(app.human_stone().label(app.lang), fg(panel_stone_label_color(app.human_stone()))),
            ]),
            Line::styled(format!(" {}", app.message), fg(ACCENT)),
        ]
    };
    frame.render_widget(
        Paragraph::new(state_lines).block(panel(&format!(" {} ", Msg::Status.text(app.lang)))),
        state,
    );

    if app.show_evaluation {
        let lines = if app.evaluation_pending {
            vec![Line::styled(format!(" {}", Msg::Calculating.text(app.lang)), fg(ACCENT))]
        } else {
            app.evaluations
                .iter()
                .take(5)
                .enumerate()
                .map(|(index, &(cell, value))| {
                    Line::from(vec![
                        Span::styled(format!(" {}. ", index + 1), fg(DIM)),
                        Span::styled(format!("{:<4}", cell_name(cell, app.game.size)), fg(TEXT)),
                        Span::styled(evaluation_text(value, app.lang), fg(evaluation_color(value))),
                    ])
                })
                .collect()
        };
        frame.render_widget(
            Paragraph::new(lines).block(panel(&format!(" {} ", Msg::TopMoves.text(app.lang)))),
            evaluation,
        );
    }

    if !replay {
        frame.render_widget(
            Paragraph::new(vec![
                Line::raw(""),
                Line::styled(
                    app.lang.stats(app.stats.wins, app.stats.losses, app.stats.draws),
                    fg(TEXT).add_modifier(Modifier::BOLD),
                ),
            ])
            .block(panel(&format!(" {} ", Msg::SessionScore.text(app.lang)))),
            stats,
        );
    }

    draw_move_log(frame, app, log);
}

fn draw_move_log(frame: &mut Frame, app: &App, area: Rect) {
    let rows = area.height.saturating_sub(2) as usize;
    let start = app.log.len().saturating_sub(rows);
    let lines = app.log[start..]
        .iter()
        .enumerate()
        .map(|(offset, &(side, stone, cell))| {
            Line::from(vec![
                Span::styled(format!(" {:>2}. ", start + offset + 1), fg(DIM)),
                Span::styled(
                    format!("{} {} ", app.side_name(side), stone.label(app.lang)),
                    fg(panel_stone_label_color(stone)),
                ),
                Span::styled(cell_name(cell, app.game.size), fg(TEXT)),
            ])
        })
        .collect::<Vec<_>>();
    frame.render_widget(Paragraph::new(lines).block(panel(&format!(" {} ", Msg::MoveLog.text(app.lang)))), area);
}

fn draw_help(frame: &mut Frame, app: &App, area: Rect) {
    let lines = if app.replay().is_some() {
        vec![
            help_line(
                &[("Space", Msg::PlayPause), ("←→", Msg::PreviousNext), ("g/G", Msg::BeginningEnd)],
                app.lang,
            ),
            help_line(
                &[("+/-", Msg::Speed), ("e", Msg::Evaluation), ("t", Msg::Title), ("q", Msg::Quit)],
                app.lang,
            ),
        ]
    } else if app.screen == Screen::GameOver {
        vec![help_line(
            &[("Enter", Msg::New), ("s", Msg::Save), ("t", Msg::Title), ("q", Msg::Quit)],
            app.lang,
        )]
    } else {
        vec![
            help_line(
                &[
                    (Msg::ArrowKeys.text(app.lang), Msg::Select),
                    ("Enter", Msg::Place),
                    ("h", Msg::Hint),
                    ("e", Msg::Evaluation),
                ],
                app.lang,
            ),
            help_line(&[("s", Msg::Save), ("n", Msg::New), ("t", Msg::Title), ("q", Msg::Quit)], app.lang),
        ]
    };

    frame.render_widget(Paragraph::new(lines).alignment(Alignment::Center).block(panel("")), area);
}

fn help_line(items: &[(&str, Msg)], lang: Lang) -> Line<'static> {
    let mut spans = Vec::new();
    for &(button, message) in items {
        spans.push(key(button));
        spans.push(Span::styled(format!(" {} ", message.text(lang)), fg(DIM)));
    }
    Line::from(spans)
}

/// 紙吹雪などを描く．画像を置いた領域（`images`）には書かない．
fn draw_particles(buffer: &mut Buffer, app: &App, area: Rect, images: &ImageRegions) {
    for particle in &app.particles {
        if !(0.0..1.0).contains(&particle.x) || !(0.0..1.0).contains(&particle.y) {
            continue;
        }
        let x = area.x + (particle.x * f32::from(area.width)) as u16;
        let y = area.y + (particle.y * f32::from(area.height)) as u16;
        if x < area.right() && y < area.bottom() && !images.covers(ratatui::layout::Position::new(x, y)) {
            buffer[(x, y)].set_char(particle.glyph).set_fg(c(particle.color));
        }
    }
}

/// 結果の枠の中の配置（[`result_layout`] を参照）．
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ResultLayout {
    pub headline: Rect,
    /// 最終局面の縮図（画像のときだけ使う）．
    pub mini: Rect,
    /// 手数・盤・ルール・難しさ・戦績・ヒントのカード（画像のとき．縮図の右）．
    pub card: Rect,
    /// 同じカード（画像を使わないとき．縮図が無いので左に寄せる）．
    pub text_card: Rect,
    pub band: Rect,
    pub legend: Rect,
    pub blunders: Rect,
    pub keys: Rect,
}

/// 結果の枠（`rect`）の中の配置．上から見出し，縮図とカード（`middle` 行），帯（2 行），凡例（`legend_rows` 行），
/// 悪手の数，キー（`key_rows` 行）．余った行は «見出しの下»・«帯の上»・«キーの上» の順に 1 行ずつ空ける．
/// 高さが足りないときは縮図とカードの行を減らす（90×27 の右の列は 20 行，枠の内側は 18 行で全部収まる）．
pub fn result_layout(rect: Rect, middle: u16, legend_rows: u16, key_rows: u16) -> ResultLayout {
    let inner = Rect::new(rect.x + 1, rect.y + 1, rect.width.saturating_sub(2), rect.height.saturating_sub(2));
    let fixed = 1 + result_image::BAND_ROWS + legend_rows + 1 + key_rows;
    let available = inner.height.saturating_sub(fixed);
    let middle = middle.min(available);
    let spare = available - middle;
    let mut y = inner.y;
    let mut take = |height: u16, gap: bool| {
        if gap {
            y += 1;
        }
        let top = y.min(inner.bottom());
        let rect = Rect::new(inner.x, top, inner.width, height.min(inner.bottom().saturating_sub(top)));
        y += height;
        rect
    };
    let headline = take(1, false);
    let middle_row = take(middle, spare >= 1);
    let band = take(result_image::BAND_ROWS, spare >= 2);
    let legend = take(legend_rows, false);
    let blunders = take(1, false);
    let keys = take(key_rows, spare >= 3);
    let mini = Rect::new(
        middle_row.x,
        middle_row.y,
        result_image::MINI_COLUMNS.min(middle_row.width),
        middle_row.height.min(result_image::MINI_ROWS),
    );
    let card_x = mini.right() + 1;
    let card = Rect::new(card_x, middle_row.y, inner.right().saturating_sub(card_x), middle_row.height);
    let text_card = Rect::new(inner.x + 1, middle_row.y, inner.width.saturating_sub(1), middle_row.height);
    ResultLayout {
        headline,
        mini,
        card,
        text_card,
        band,
        legend,
        blunders,
        keys,
    }
}

/// 結果の枠のキー．リプレイでは `← 1 手戻る`・`g 先頭へ`・`t タイトル`・`q 終了`．
fn result_keys(app: &App) -> Vec<(&'static str, &'static str)> {
    if app.replay().is_some() {
        vec![
            ("←", Msg::BackOne.text(app.lang)),
            ("g", Msg::Beginning.text(app.lang)),
            ("t", Msg::Title.text(app.lang)),
            ("q", Msg::Quit.text(app.lang)),
        ]
    } else {
        vec![
            ("Enter", Msg::NewGame.text(app.lang)),
            ("s", Msg::Save.text(app.lang)),
            ("t", Msg::Title.text(app.lang)),
            ("q", Msg::Quit.text(app.lang)),
        ]
    }
}

/// キーの説明を `width` に収まるように行に分ける（1 行に入りきらないときは折り返し，文言を切らない）．
fn key_lines(items: &[(&str, &str)], width: u16) -> Vec<Line<'static>> {
    wrap_items(
        items
            .iter()
            .map(|&(button, description)| vec![key(button), Span::styled(format!(" {description}"), fg(DIM))])
            .collect(),
        width,
        3,
    )
}

/// 部品（スパンの並び）を，間に `gap` 個の空白を挟んで `width` に収まるように行へ詰める．
fn wrap_items(items: Vec<Vec<Span<'static>>>, width: u16, gap: usize) -> Vec<Line<'static>> {
    let width = usize::from(width);
    let mut lines: Vec<Vec<Span<'static>>> = Vec::new();
    let mut current: Vec<Span<'static>> = Vec::new();
    let mut used = 0;
    for item in items {
        let item_width: usize = item.iter().map(Span::width).sum();
        if !current.is_empty() && used + gap + item_width > width {
            lines.push(std::mem::take(&mut current));
            used = 0;
        }
        if !current.is_empty() {
            current.push(Span::raw(" ".repeat(gap)));
            used += gap;
        }
        current.extend(item);
        used += item_width;
    }
    if !current.is_empty() {
        lines.push(current);
    }
    lines.into_iter().map(Line::from).collect()
}

/// 結果のカード: 手数，盤の大きさ，ルール，（通常の対局だけ）難しさ・セッション戦績・ヒントを使った回数（使ったときだけ）．
fn result_card(app: &App) -> Vec<Line<'static>> {
    let lang = app.lang;
    let mut lines = vec![
        Line::styled(lang.moves_count(app.game.history.len()), fg(TEXT).add_modifier(Modifier::BOLD)),
        Line::styled(lang.card_item(Msg::Board.text(lang), &lang.board_size(app.game.size)), fg(TEXT)),
        Line::styled(lang.card_item(Msg::Rule.text(lang), app.game.rule.label(lang)), fg(TEXT)),
    ];
    if app.replay().is_none() {
        lines.push(Line::styled(
            lang.card_item(Msg::Difficulty.text(lang), app.difficulty.label(lang)),
            fg(TEXT),
        ));
        lines.push(Line::styled(Msg::SessionScore.text(lang), fg(DIM)));
        lines.push(Line::styled(
            lang.compact_stats(app.stats.wins, app.stats.losses, app.stats.draws),
            fg(TEXT),
        ));
        if app.hints_used > 0 {
            lines.push(Line::styled(lang.hints_used(app.hints_used), fg(TEXT)));
        }
    }
    lines
}

/// 帯の色見本（`■`）．黒石の色は暗い背景では見えないので，帯と同じ木目の色の地に描く．
fn swatch(glyph: &'static str, rgb: Rgb) -> Span<'static> {
    Span::styled(glyph, Style::new().fg(c(rgb)).bg(c(BOARD_BG)))
}

/// 帯の凡例（«推定» と明記する）: 優勢＝表示する側の石の色，互角＝中立，劣勢＝相手の石の色，悪手＝三角．
/// 1 行に入りきらないときは部品の切れ目で折り返す（文言を切らない）．
pub fn trail_legend(lang: Lang, perspective_stone: Stone, width: u16) -> Vec<Line<'static>> {
    let item = |glyph: Span<'static>, label: Msg| vec![glyph, Span::styled(format!(" {}", label.text(lang)), fg(DIM))];
    let mut first = vec![Span::styled(format!("{} ", Msg::Estimate.text(lang)), fg(DIM))];
    first.extend(item(swatch("■", stone_color(perspective_stone)), Msg::Ahead));
    wrap_items(
        vec![
            first,
            item(swatch("■", result_image::NEUTRAL), Msg::Even),
            item(swatch("■", stone_color(perspective_stone.other())), Msg::Behind),
            item(Span::styled("▲", fg(TEXT)), Msg::Blunder),
        ],
        width,
        1,
    )
}

/// 結果の枠に要る凡例の行数．
fn legend_rows(app: &App, width: u16) -> u16 {
    trail_legend(app.lang, Stone::Black, width).len() as u16
}

/// 表示の幅が `max` を超える名前を «…» で切り詰める．
fn fit_name(name: &str, max: usize) -> String {
    if Span::raw(name).width() <= max {
        return name.to_string();
    }
    let mut out = String::new();
    let mut used = 0;
    for ch in name.chars() {
        let width = Span::raw(ch.to_string()).width();
        if used + width + 1 > max {
            break;
        }
        out.push(ch);
        used += width;
    }
    out.push('…');
    out
}

/// 2 つの名前を，`fixed` の幅の文言と合わせて `width` に収まる長さにする．
fn fit_names(names: [&str; 2], fixed: usize, width: u16) -> [String; 2] {
    let available = usize::from(width).saturating_sub(fixed);
    let widths = names.map(|name| Span::raw(name).width());
    let limits = if widths[0] + widths[1] <= available {
        widths
    } else if widths[0].min(widths[1]) <= available / 2 {
        if widths[0] <= widths[1] {
            [widths[0], available - widths[0]]
        } else {
            [available - widths[1], widths[1]]
        }
    } else {
        [available / 2, available / 2]
    };
    [fit_name(names[0], limits[0].max(2)), fit_name(names[1], limits[1].max(2))]
}

/// 悪手の数の行（表示する側が先）．
fn blunder_line(lang: Lang, names: [&str; 2], stones: [Stone; 2], counts: [usize; 2], width: u16) -> Line<'static> {
    let label = Msg::Blunders.text(lang);
    let fixed = Line::raw(format!("{label}   {}   {}", counts[0], counts[1])).width();
    let [first, second] = fit_names(names, fixed, width);
    Line::from(vec![
        Span::styled(format!("{label}  "), fg(DIM)),
        Span::styled(
            format!("{first} {}", counts[0]),
            fg(panel_stone_label_color(stones[0])).add_modifier(Modifier::BOLD),
        ),
        Span::raw("  "),
        Span::styled(
            format!("{second} {}", counts[1]),
            fg(panel_stone_label_color(stones[1])).add_modifier(Modifier::BOLD),
        ),
    ])
}

/// 画像を使わないときの帯: 1 手 1 字の色付き «■»（悪手は «▲»）を木目の色の地に並べる．
/// 折り返さず，入りきらない分は前を省いて «…» を付ける．
pub fn text_band(points: &[TrailPoint], segments: &[result_image::BandSegment], width: u16) -> Line<'static> {
    let width = usize::from(width);
    let (ellipsis, start) = if points.len() > width {
        (true, points.len() - width.saturating_sub(1))
    } else {
        (false, 0)
    };
    let mut spans = Vec::with_capacity(points.len() - start + 1);
    if ellipsis {
        spans.push(Span::styled("…", fg(DIM)));
    }
    for (point, segment) in points[start..].iter().zip(&segments[start..]) {
        spans.push(swatch(if point.blunder { "▲" } else { "■" }, segment.color));
    }
    Line::from(spans)
}

fn draw_result(frame: &mut Frame, app: &App, rect: Rect) {
    let outcome = app.display_outcome.clone().or_else(|| app.game.outcome());
    let color = match outcome.as_ref() {
        Some(Outcome::Win { side: Side::Human, .. }) => TEAL,
        Some(Outcome::Win { side: Side::Cpu, .. }) => DANGER,
        Some(Outcome::Draw) => PURPLE,
        None => ACCENT,
    };
    let headline = if app.replay().is_some() {
        app.message.clone()
    } else {
        match outcome.as_ref() {
            Some(Outcome::Win { side: Side::Human, .. }) => Msg::HumanWins.text(app.lang),
            Some(Outcome::Win { side: Side::Cpu, .. }) => Msg::CpuWins.text(app.lang),
            Some(Outcome::Draw) => Msg::Draw.text(app.lang),
            None => Msg::EndOfRecord.text(app.lang),
        }
        .into()
    };
    let pulse = if (app.frame / 8).is_multiple_of(2) { color } else { shade(color, -65) };
    frame.render_widget(Clear, rect);
    frame.render_widget(
        panel(&format!(" {} ", Msg::Result.text(app.lang)))
            .border_style(fg(pulse))
            .style(Style::new().bg(c(BG))),
        rect,
    );

    let inner_width = rect.width.saturating_sub(2);
    let card = result_card(app);
    let keys = key_lines(&result_keys(app), inner_width);
    let images = graphics_enabled(app);
    let middle = (card.len() as u16).max(if images { result_image::MINI_ROWS } else { 0 });
    let layout = result_layout(rect, middle, legend_rows(app, inner_width), keys.len() as u16);

    frame.render_widget(
        Paragraph::new(Line::styled(headline, fg(color).add_modifier(Modifier::BOLD))).alignment(Alignment::Center),
        layout.headline,
    );
    let mini = images && draw_result_mini(frame, app, layout.mini);
    frame.render_widget(Paragraph::new(card), if mini { layout.card } else { layout.text_card });

    let perspective = app.trail_perspective();
    let perspective_stone = app.game.stone_for(perspective);
    frame.render_widget(
        Paragraph::new(trail_legend(app.lang, perspective_stone, layout.legend.width)).alignment(Alignment::Center),
        layout.legend,
    );
    match &app.result_trail {
        ResultTrail::Ready(trail) => {
            let first = trail.first;
            let stone_for = |side: Side| if side == first { Stone::Black } else { Stone::White };
            let segments = result_image::band_segments(&trail.points, trail.perspective, stone_for);
            if !draw_result_band(frame, app, layout.band, &segments) {
                frame.render_widget(
                    Paragraph::new(text_band(&trail.points, &segments, layout.band.width)),
                    Rect::new(
                        layout.band.x,
                        layout.band.bottom().saturating_sub(1),
                        layout.band.width,
                        layout.band.height.min(1),
                    ),
                );
            }
            let other = trail.perspective.other();
            let counts = blunder_counts(&trail.points);
            frame.render_widget(
                Paragraph::new(blunder_line(
                    app.lang,
                    [app.side_name(trail.perspective), app.side_name(other)],
                    [stone_for(trail.perspective), stone_for(other)],
                    [counts.of(trail.perspective), counts.of(other)],
                    layout.blunders.width,
                ))
                .alignment(Alignment::Center),
                layout.blunders,
            );
        }
        ResultTrail::Solving | ResultTrail::Idle => {
            frame.render_widget(
                Paragraph::new(Span::styled(Msg::Analyzing.text(app.lang), fg(ACCENT))).alignment(Alignment::Center),
                Rect::new(
                    layout.band.x,
                    layout.band.bottom().saturating_sub(1),
                    layout.band.width,
                    layout.band.height.min(1),
                ),
            );
        }
    }
    frame.render_widget(Paragraph::new(keys).alignment(Alignment::Center), layout.keys);
}

/// 最終局面の縮図を画像で置く．画像を使えないときは何もせず `false` を返す（縮図は出さない）．
fn draw_result_mini(frame: &mut Frame, app: &App, rect: Rect) -> bool {
    if !graphics_enabled(app) || rect.width < result_image::MINI_COLUMNS || rect.height < 3 {
        return false;
    }
    let scene = result_image::MiniScene::final_position(&app.game);
    let mut cache = app.result_images.borrow_mut();
    let Some(protocol) = cache.mini_protocol(&app.graphics, &scene, rect.width, rect.height) else {
        return false;
    };
    place_image(frame.buffer_mut(), protocol, rect);
    true
}

/// 評価の推移の帯を画像で置く．画像を使えないときは何もせず `false` を返す（文字の帯で描く）．
fn draw_result_band(frame: &mut Frame, app: &App, rect: Rect, segments: &[result_image::BandSegment]) -> bool {
    let Some(cell_pixels) = app.graphics.cell_pixels else {
        return false;
    };
    if !graphics_enabled(app) || rect.width < 2 || rect.height < result_image::BAND_ROWS || segments.is_empty() {
        return false;
    }
    let window = result_image::band_window(segments.len(), rect.width, cell_pixels);
    let image_rect = Rect::new(rect.right() - window.columns, rect.y, window.columns, result_image::BAND_ROWS);
    let mut cache = app.result_images.borrow_mut();
    let Some(protocol) = cache.band_protocol(&app.graphics, &segments[window.start..], image_rect.width, image_rect.height) else {
        return false;
    };
    place_image(frame.buffer_mut(), protocol, image_rect);
    if window.ellipsis {
        frame.render_widget(Paragraph::new(Span::styled("…", fg(DIM))), Rect::new(rect.x, rect.bottom() - 1, 1, 1));
    }
    true
}
