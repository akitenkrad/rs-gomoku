//! 結果画面の画像（最終局面の縮図と評価の推移の帯）の画素．

use std::path::PathBuf;

use rs_gomoku::analysis::{Standing, estimate_limits, evaluation_trail};
use rs_gomoku::game::{Game, Outcome, Rule, Side, Stone};
use rs_gomoku::graphics::{CellPixels, GraphicsDetection, GraphicsMode, GraphicsReason};
use rs_gomoku::record::Record;
use rs_gomoku::ui::result_image::{
    BAND_ROWS, BandSegment, MIN_SEGMENT_PIXELS, MINI_COLUMNS, MINI_ROWS, MiniGeometry, MiniScene, NEUTRAL, ResultImageCache, band_rows,
    band_segments, band_window, render_band, render_mini, segment_span, standing_color,
};
use rs_gomoku::ui::{BG, BOARD_BG, DANGER, Rgb, stone_color};
use term_graphics::image_cache::pixmap_to_image;
use tiny_skia::{Pixmap, PixmapPaint, Transform};

use super::analysis::{no_five_draw, record};

const CELLS: [CellPixels; 4] = [
    CellPixels::new(9, 20),
    CellPixels::new(8, 16),
    CellPixels::new(10, 21),
    CellPixels::new(7, 15),
];

/// 結果の枠の内側の幅（右の列 34 − 枠 2）．
const BAND_COLUMNS: u16 = 32;

const BLACK: Rgb = (20, 20, 20);
const WHITE: Rgb = (244, 241, 232);

fn rgb_at(pixmap: &Pixmap, x: u32, y: u32) -> Rgb {
    let pixel = pixmap.pixel(x, y).expect("pixel inside the image");
    (pixel.red(), pixel.green(), pixel.blue())
}

fn final_game(record: &Record) -> Game {
    record.game_at(record.moves.len()).unwrap()
}

fn stone_for(first: Side) -> impl Fn(Side) -> Stone {
    move |side| if side == first { Stone::Black } else { Stone::White }
}

/// 先手（黒）が `(column, row)` から右下へ斜めに 5 つ並べて勝つ対局（白は 1 段下の行に置く）．
fn diagonal_win(size: usize, first: Side) -> Game {
    let mut game = Game::new(size, Rule::Freestyle, first);
    for step in 0..5 {
        game.play((1 + step) * size + 1 + step).unwrap();
        if step < 4 {
            game.play((size - 1) * size + step * 2).unwrap();
        }
    }
    game
}

#[test]
fn stone_colours_are_the_stone_colours_of_the_board() {
    assert_eq!(stone_color(Stone::Black), BLACK);
    assert_eq!(stone_color(Stone::White), WHITE);
}

#[test]
fn image_sizes_are_cells_times_cell_pixels() {
    let scene = MiniScene::final_position(&final_game(&record("black-wins-15.gmkrec")));
    let segments = vec![BandSegment { color: BLACK, blunder: None }; 15];
    for cell in CELLS {
        let mini = render_mini(&scene, cell, MINI_COLUMNS, MINI_ROWS);
        assert_eq!(
            (mini.width(), mini.height()),
            (
                u32::from(MINI_COLUMNS) * u32::from(cell.width),
                u32::from(MINI_ROWS) * u32::from(cell.height)
            ),
            "{cell:?}"
        );
        let band = render_band(&segments, cell, BAND_COLUMNS, BAND_ROWS);
        assert_eq!(
            (band.width(), band.height()),
            (
                u32::from(BAND_COLUMNS) * u32::from(cell.width),
                u32::from(BAND_ROWS) * u32::from(cell.height)
            ),
            "{cell:?}"
        );
        assert_eq!(
            pixmap_to_image(band).dimensions(),
            (u32::from(BAND_COLUMNS) * u32::from(cell.width), 2 * u32::from(cell.height))
        );
    }
}

#[test]
fn mini_stones_the_winning_line_and_the_last_move_have_their_colours() {
    let games = [
        final_game(&record("black-wins-15.gmkrec")),
        diagonal_win(7, Side::Human),
        diagonal_win(15, Side::Cpu),
        diagonal_win(19, Side::Human),
    ];
    for game in games {
        let Some(Outcome::Win { cells: winning, .. }) = game.outcome() else {
            panic!("the test games are won");
        };
        let last = game.history.last().unwrap().1;
        let scene = MiniScene::final_position(&game);
        assert_eq!(scene.last_move, Some(last));
        for cell in CELLS {
            let pixmap = render_mini(&scene, cell, MINI_COLUMNS, MINI_ROWS);
            let geometry = MiniGeometry::new(game.size, cell, MINI_COLUMNS, MINI_ROWS);
            // 15 路でも石が判別できる大きさ（交点の間隔 6 画素以上，石の直径 5 画素以上）．
            if game.size <= 15 {
                assert!(geometry.pitch >= 6.0, "{} {cell:?}: pitch {}", game.size, geometry.pitch);
                assert!(geometry.radius * 2.0 >= 5.0, "{} {cell:?}", game.size);
            }
            for index in 0..game.size * game.size {
                let (cx, cy) = geometry.center(index);
                let center = rgb_at(&pixmap, cx as u32, cy as u32);
                let expected = if index == last {
                    // 最後の一手は相手の色の印（勝ちの線の上に描く）．
                    stone_color(game.stone_at(index).unwrap().other())
                } else if winning.contains(&index) {
                    DANGER
                } else {
                    game.stone_at(index).map_or(center, stone_color)
                };
                assert_eq!(center, expected, "{} {cell:?} cell {index}", game.size);
                if game.stone_at(index).is_none() {
                    assert_ne!(center, BLACK, "{} {cell:?} empty {index}", game.size);
                    assert_ne!(center, WHITE, "{} {cell:?} empty {index}", game.size);
                }
            }
            // 勝ちの線は最後の一手の印の外側（石の内側）も通る．
            let (lx, ly) = geometry.center(last);
            let other = winning.iter().copied().find(|&index| index != last).unwrap();
            let (ox, oy) = geometry.center(other);
            // `f32::signum` は 0 にも 1 を返すので，向きは自前で求める．
            let sign = |value: f32| {
                if value > 0.0 {
                    1.0
                } else if value < 0.0 {
                    -1.0
                } else {
                    0.0
                }
            };
            let (dx, dy): (f32, f32) = (sign(ox - lx), sign(oy - ly));
            let reach = geometry.radius * 0.7;
            let step = reach / (dx * dx + dy * dy).sqrt();
            // 線の縁はアンチエイリアスで背景と混ざるので，DANGER の色合い（赤が強く，緑・青が弱い）かを見る．
            let (r, g, b) = rgb_at(&pixmap, (lx + dx * step) as u32, (ly + dy * step) as u32);
            assert!(r > 200 && g < 150 && b < 160, "{} {cell:?}: ({r}, {g}, {b})", game.size);
            // 盤の外は背景，盤の板は木目の色．
            assert_eq!(rgb_at(&pixmap, 0, 0), BG, "{} {cell:?}", game.size);
            assert_eq!(
                rgb_at(&pixmap, geometry.left as u32 + 1, geometry.top as u32 + 1),
                BOARD_BG,
                "{} {cell:?}",
                game.size
            );
        }
    }
}

#[test]
fn an_unfinished_or_drawn_game_has_no_danger_line() {
    let draw = {
        let mut game = Game::new(7, Rule::Freestyle, Side::Human);
        for cell in no_five_draw(7) {
            game.play(cell).unwrap();
        }
        assert_eq!(game.outcome(), Some(Outcome::Draw));
        game
    };
    for game in [
        final_game(&record("unfinished.gmkrec")),
        final_game(&record("small-9.gmkrec")),
        final_game(&record("overline-standard.gmkrec")),
        draw,
    ] {
        let scene = MiniScene::final_position(&game);
        assert!(scene.winning.is_empty());
        let pixmap = render_mini(&scene, CELLS[0], MINI_COLUMNS, MINI_ROWS);
        assert!(!pixmap.pixels().iter().any(|p| (p.red(), p.green(), p.blue()) == DANGER));
    }
}

#[test]
fn band_segments_have_the_colour_of_their_value_and_blunders_have_a_marker() {
    let segments = [
        BandSegment { color: BLACK, blunder: None },
        BandSegment {
            color: NEUTRAL,
            blunder: Some(WHITE),
        },
        BandSegment {
            color: WHITE,
            blunder: Some(BLACK),
        },
        BandSegment { color: WHITE, blunder: None },
    ];
    for cell in CELLS {
        let pixmap = render_band(&segments, cell, BAND_COLUMNS, BAND_ROWS);
        let rows = band_rows(pixmap.height());
        let bar_y = ((rows.bar_top + rows.bar_bottom) / 2.0) as u32;
        let marker_y = ((rows.marker_top + rows.marker_bottom) / 2.0 + 1.0) as u32;
        for (index, segment) in segments.iter().enumerate() {
            let (left, right) = segment_span(index, segments.len(), pixmap.width());
            let center = (left + right) / 2;
            assert_eq!(rgb_at(&pixmap, center, bar_y), segment.color, "{cell:?} segment {index}");
            match segment.blunder {
                Some(tint) => assert_eq!(rgb_at(&pixmap, center, marker_y), tint, "{cell:?} marker {index}"),
                None => assert_eq!(rgb_at(&pixmap, center, marker_y), BOARD_BG, "{cell:?} no marker {index}"),
            }
        }
        // 帯は木目の色の板の上に描く（黒石の色が見えるように）．
        assert_eq!(rgb_at(&pixmap, 0, 0), BOARD_BG, "{cell:?}");
    }
}

#[test]
fn standing_colours_follow_the_perspective_stone() {
    assert_eq!(standing_color(Standing::Ahead, Stone::Black), BLACK);
    assert_eq!(standing_color(Standing::Behind, Stone::Black), WHITE);
    assert_eq!(standing_color(Standing::Ahead, Stone::White), WHITE);
    assert_eq!(standing_color(Standing::Behind, Stone::White), BLACK);
    assert_eq!(standing_color(Standing::Even, Stone::Black), NEUTRAL);
    assert_eq!(standing_color(Standing::Even, Stone::White), NEUTRAL);
    for colour in [BLACK, WHITE, BOARD_BG, BG] {
        assert_ne!(NEUTRAL, colour);
    }
}

#[test]
fn band_colours_follow_the_trail_of_a_real_game() {
    let record = record("black-wins-15.gmkrec");
    for perspective in [Side::Human, Side::Cpu] {
        let points = evaluation_trail(record.size, record.rule, record.first, &record.moves, perspective, estimate_limits());
        let segments = band_segments(&points, perspective, stone_for(record.first));
        let cell = CellPixels::new(9, 20);
        let pixmap = render_band(&segments, cell, BAND_COLUMNS, BAND_ROWS);
        let rows = band_rows(pixmap.height());
        let bar_y = ((rows.bar_top + rows.bar_bottom) / 2.0) as u32;
        let marker_y = ((rows.marker_top + rows.marker_bottom) / 2.0 + 1.0) as u32;
        let perspective_stone = stone_for(record.first)(perspective);
        for (index, point) in points.iter().enumerate() {
            let (left, right) = segment_span(index, points.len(), pixmap.width());
            let center = (left + right) / 2;
            assert_eq!(
                rgb_at(&pixmap, center, bar_y),
                standing_color(point.standing, perspective_stone),
                "segment {index}"
            );
            let expected_marker = if point.blunder {
                stone_color(stone_for(record.first)(point.mover))
            } else {
                BOARD_BG
            };
            assert_eq!(rgb_at(&pixmap, center, marker_y), expected_marker, "marker {index}");
        }
        // 黒（Alice）が勝つ対局: 最後の区画はどちらから見ても黒，悪手（Bob の 1 手）の印は白．
        assert_eq!(segments.last().unwrap().color, BLACK);
        assert_eq!(segments.iter().filter_map(|segment| segment.blunder).collect::<Vec<_>>(), [WHITE]);
        // 初めの 8 手は互角（中立の色）．
        assert!(segments[..8].iter().all(|segment| segment.color == NEUTRAL));
    }
}

#[test]
fn long_trails_keep_the_last_half_width_moves_and_show_an_ellipsis() {
    let cell = CellPixels::new(9, 20);
    // 32 セル × 9 px = 288 px．144 手までは 1 区画 2 px 以上で全部入る．
    assert!(!band_window(144, BAND_COLUMNS, cell).ellipsis);
    // 15 路を埋め尽くす 225 手・19 路の 361 手は前を省き，最後の «帯の幅 ÷ 2» 手だけを描く．
    for count in [145, 225, 361] {
        let window = band_window(count, BAND_COLUMNS, cell);
        assert!(window.ellipsis, "{count}");
        assert_eq!(window.columns, BAND_COLUMNS - 1);
        assert_eq!(count - window.start, 31 * 9 / 2, "{count}");
        let width = u32::from(window.columns) * 9;
        for index in 0..count - window.start {
            let (left, right) = segment_span(index, count - window.start, width);
            assert!(right - left >= MIN_SEGMENT_PIXELS, "segment {index} is {left}..{right}");
        }
    }
    // 細いセル（7 px）でも同じ規則．
    let narrow = band_window(225, BAND_COLUMNS, CellPixels::new(7, 15));
    assert_eq!(225 - narrow.start, 31 * 7 / 2);
}

#[test]
fn cache_reuses_the_same_images() {
    let detection = GraphicsDetection {
        mode: GraphicsMode::Kitty,
        cell_pixels: Some(CellPixels::new(9, 20)),
        reason: GraphicsReason::QueryUnavailable,
    };
    let mut cache = ResultImageCache::new();
    let scene = MiniScene::final_position(&final_game(&record("black-wins-15.gmkrec")));
    let segments = vec![BandSegment { color: BLACK, blunder: None }; 5];
    for _ in 0..3 {
        assert!(cache.mini_protocol(&detection, &scene, MINI_COLUMNS, MINI_ROWS).is_some());
        assert!(cache.band_protocol(&detection, &segments, BAND_COLUMNS, BAND_ROWS).is_some());
    }
    assert_eq!(cache.build_count(), 2);
    let off = GraphicsDetection::default();
    assert!(cache.mini_protocol(&off, &scene, MINI_COLUMNS, MINI_ROWS).is_none());
}

/// 結果画面の画像を PNG に書き出す（目で確かめる用）．`UI_IMAGE_PNG_DIR` に出力先のディレクトリを渡す．
/// 結果の枠の中と同じ並び（縮図は内側の左端，帯は縮図の下）にまとめた 1 枚を書く．
#[test]
#[ignore = "writes PNG files for visual inspection when UI_IMAGE_PNG_DIR is set"]
fn result_image_png_export() {
    let Some(dir) = std::env::var_os("UI_IMAGE_PNG_DIR") else {
        println!("UI_IMAGE_PNG_DIR is not set; nothing written");
        return;
    };
    let dir = PathBuf::from(dir);
    std::fs::create_dir_all(&dir).unwrap();
    // 帯の切り詰めが効く長い対局: 15 路を五ができないように埋め尽くす 225 手の引き分け．
    let long = Record {
        size: 15,
        rule: Rule::Freestyle,
        first: Side::Human,
        names: [None, None],
        moves: no_five_draw(15),
    };
    let records = [
        ("black_wins", record("black-wins-15.gmkrec")),
        ("small", record("small-9.gmkrec")),
        ("overline", record("overline-standard.gmkrec")),
        ("long", long),
    ];
    let cell = CellPixels::new(9, 20);
    for (name, record) in records {
        let game = final_game(&record);
        let perspective = record.first;
        let points = evaluation_trail(record.size, record.rule, record.first, &record.moves, perspective, estimate_limits());
        let segments = band_segments(&points, perspective, stone_for(record.first));
        let window = band_window(segments.len(), BAND_COLUMNS, cell);
        println!(
            "{name}: {} moves, outcome {:?}, band window {window:?}, blunders {}",
            points.len(),
            game.outcome().map(|outcome| matches!(outcome, Outcome::Draw)),
            points.iter().filter(|point| point.blunder).count()
        );
        let mini = render_mini(&MiniScene::final_position(&game), cell, MINI_COLUMNS, MINI_ROWS);
        let band = render_band(&segments[window.start..], cell, window.columns, BAND_ROWS);
        let mut sheet = Pixmap::new(u32::from(BAND_COLUMNS) * u32::from(cell.width), 10 * u32::from(cell.height)).unwrap();
        sheet.fill(tiny_skia::Color::from_rgba8(BG.0, BG.1, BG.2, 255));
        let paint = PixmapPaint::default();
        sheet.draw_pixmap(0, 0, mini.as_ref(), &paint, Transform::identity(), None);
        let band_x = i32::from(BAND_COLUMNS - window.columns) * i32::from(cell.width);
        sheet.draw_pixmap(band_x, 8 * i32::from(cell.height), band.as_ref(), &paint, Transform::identity(), None);
        let path = dir.join(format!("result_{name}_9x20.png"));
        pixmap_to_image(sheet).save(&path).unwrap();
        println!("wrote {}", path.display());
    }
}
