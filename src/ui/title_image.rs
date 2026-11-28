//! タイトルロゴを 1 枚の画像に描き，端末の画像プロトコルで置く．
//!
//! «GOMOKU» を内蔵の線画フォント（[`term_graphics::strokes`]）で描き，左右に黒・白の石を添える．
//! 線の端は丸め，太い半透明の線を下に重ねて外側に弱い光を出す．画像は動かさない（送り直さないため）．
//! 画像の領域は文字のロゴ（`draw_title` の `● ○ ● ○ ●` と `rs-gomoku` の 2 行）と同じ行に置く．副題の行は文字のまま．
//! 幅は領域に合わせて [`MIN_LOGO_COLUMNS`]〜[`MAX_LOGO_COLUMNS`] セル．入りきらないときは文字のロゴで描く．
//! [`TitleImageCache`] は «1 セルの画素数＋セル数» を鍵に，画像と protocol を作り直さずに使い回す．

use ratatui::layout::{Rect, Size};
use ratatui_image::protocol::Protocol;
use term_graphics::image_cache::ImageCache;
use term_graphics::strokes::{TextStyle, draw_glyph, glyph, glyph_aspect};
use tiny_skia::{Color, Pixmap};

use super::board_image::draw_stone;
use super::{ACCENT, BG, Rgb, TEAL};
use crate::game::Stone;
use crate::graphics::{CellPixels, GraphicsDetection};

/// ロゴの画像の高さ（セル）．文字のロゴの 2 行（石の行と `rs-gomoku` の行）と同じ．
pub const LOGO_ROWS: u16 = 2;
/// ロゴの画像の幅の上限と下限（セル）．
pub const MAX_LOGO_COLUMNS: u16 = 44;
pub const MIN_LOGO_COLUMNS: u16 = 30;
/// ロゴの文字列．
pub const LOGO_TEXT: &str = "GOMOKU";

/// 字と字の間の空き（字の高さに対する比）．
const LETTER_GAP: f32 = 0.3;
/// 石の直径と，石と字の間の空き（字の高さに対する比）．
const STONE_DIAMETER: f32 = 0.95;
const STONE_GAP: f32 = 0.55;
/// 字の高さの上限（画像の高さに対する比）．
const FILL: f32 = 0.66;
/// 線の太さ（字の高さに対する比）と最小値（画素）．
const STROKE: f32 = 0.13;
const MIN_STROKE: f32 = 2.0;
/// 光の線の太さ（本体の線の太さに対する倍率）と不透明度．
const GLOW_FACTOR: f32 = 2.6;
const GLOW_ALPHA: u8 = 56;

/// 置いた 1 字（字形の箱と線の太さ）．
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedGlyph {
    pub character: char,
    pub left: f32,
    pub top: f32,
    pub width: f32,
    pub height: f32,
    pub stroke: f32,
    pub color: Rgb,
}

impl PlacedGlyph {
    /// 光を含めた，この字が画素を描きうる範囲 `(left, top, right, bottom)`（画素）．
    pub fn ink_box(&self) -> (f32, f32, f32, f32) {
        let reach = glow_reach(self.stroke);
        (
            self.left - reach,
            self.top - reach,
            self.left + self.width + reach,
            self.top + self.height + reach,
        )
    }
}

/// 飾りの石の位置（中心と半径．画素）．
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PlacedStone {
    pub stone: Stone,
    pub cx: f32,
    pub cy: f32,
    pub radius: f32,
}

/// ロゴの配置．
#[derive(Clone, Debug, PartialEq)]
pub struct LogoLayout {
    pub glyphs: Vec<PlacedGlyph>,
    pub stones: [PlacedStone; 2],
}

/// 字形の箱から光の外縁（アンチエイリアスの 1 画素を含む）までの距離．
fn glow_reach(stroke: f32) -> f32 {
    stroke * GLOW_FACTOR / 2.0 + 1.0
}

/// ロゴの画像の大きさ（画素）．
pub fn logo_pixel_size(cell_pixels: CellPixels, columns: u16, rows: u16) -> (u32, u32) {
    (
        u32::from(columns) * u32::from(cell_pixels.width),
        u32::from(rows) * u32::from(cell_pixels.height),
    )
}

/// 文字のロゴの 2 行（`logo`）の中で，ロゴの画像を置く領域．中央に置く．
/// 入りきらないときは `None`（文字のロゴで描く）．
pub fn logo_area(logo: Rect) -> Option<Rect> {
    let columns = logo.width.saturating_sub(4).min(MAX_LOGO_COLUMNS);
    if columns < MIN_LOGO_COLUMNS || logo.height < LOGO_ROWS {
        return None;
    }
    Some(Rect::new(logo.x + (logo.width - columns) / 2, logo.y, columns, LOGO_ROWS))
}

/// 字の高さを 1 としたときの行の幅（石を含む）．
fn row_units() -> f32 {
    let count = LOGO_TEXT.chars().count();
    let text = LOGO_TEXT.chars().map(glyph_aspect).sum::<f32>() + LETTER_GAP * count.saturating_sub(1) as f32;
    text + 2.0 * (STONE_DIAMETER + STONE_GAP)
}

/// ロゴの全字と石の位置．
pub fn layout_logo(cell_pixels: CellPixels, columns: u16, rows: u16) -> LogoLayout {
    let (width, height) = logo_pixel_size(cell_pixels, columns, rows);
    let (width, height) = (width as f32, height as f32);
    let units = row_units();
    let mut glyph_height = (height * FILL).min(width / units);
    let stroke = (glyph_height * STROKE).max(MIN_STROKE);
    let margin = glow_reach(stroke);
    glyph_height = glyph_height.min(((width - margin * 2.0) / units).max(1.0));
    let mut x = (width - glyph_height * units) / 2.0;
    let y = (height - glyph_height) / 2.0;
    let radius = glyph_height * STONE_DIAMETER / 2.0;
    let left_stone = PlacedStone {
        stone: Stone::Black,
        cx: x + radius,
        cy: height / 2.0,
        radius,
    };
    x += glyph_height * (STONE_DIAMETER + STONE_GAP);
    let mut glyphs = Vec::new();
    for character in LOGO_TEXT.chars() {
        let glyph_width = glyph_height * glyph_aspect(character);
        glyphs.push(PlacedGlyph {
            character,
            left: x,
            top: y,
            width: glyph_width,
            height: glyph_height,
            stroke,
            color: ACCENT,
        });
        x += glyph_width + glyph_height * LETTER_GAP;
    }
    x += glyph_height * (STONE_GAP - LETTER_GAP);
    let right_stone = PlacedStone {
        stone: Stone::White,
        cx: x + radius,
        cy: height / 2.0,
        radius,
    };
    LogoLayout {
        glyphs,
        stones: [left_stone, right_stone],
    }
}

fn draw_placed(pixmap: &mut Pixmap, item: &PlacedGlyph, width: f32, alpha: u8) {
    if let Some(strokes) = glyph(item.character) {
        draw_glyph(
            pixmap,
            strokes,
            item.left,
            item.top,
            item.width,
            item.height,
            TextStyle {
                height: item.height,
                width,
                color: item.color,
                alpha,
            },
        );
    }
}

/// ロゴを 1 枚の画像に描く．大きさは «セル数 × 1 セルの画素数» にぴったり合う．
pub fn render_logo(cell_pixels: CellPixels, columns: u16, rows: u16) -> Pixmap {
    let (width, height) = logo_pixel_size(cell_pixels, columns, rows);
    let mut pixmap = Pixmap::new(width.max(1), height.max(1)).expect("nonzero logo dimensions");
    pixmap.fill(Color::from_rgba8(BG.0, BG.1, BG.2, 255));
    let layout = layout_logo(cell_pixels, columns, rows);
    // 光（太い半透明の線）を先に全部描き，その上に本体の線を重ねる．
    for item in &layout.glyphs {
        draw_placed(&mut pixmap, item, item.stroke * GLOW_FACTOR, GLOW_ALPHA);
    }
    for item in &layout.glyphs {
        draw_placed(&mut pixmap, item, item.stroke, 255);
    }
    // 石: 暗い背景でも黒石の輪郭が見えるよう，TEAL の弱い光の輪を下に敷く．
    for stone in &layout.stones {
        if let Some(path) = tiny_skia::PathBuilder::from_circle(stone.cx, stone.cy, stone.radius + 1.5) {
            let mut paint = tiny_skia::Paint::default();
            paint.set_color(Color::from_rgba8(TEAL.0, TEAL.1, TEAL.2, 90));
            paint.anti_alias = true;
            pixmap.fill_path(&path, &paint, tiny_skia::FillRule::Winding, tiny_skia::Transform::identity(), None);
        }
        draw_stone(&mut pixmap, stone.cx, stone.cy, stone.radius, stone.stone, false);
    }
    pixmap
}

/// 画像のキャッシュ鍵．
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct TitleImageKey {
    pub cell_pixels: CellPixels,
    pub columns: u16,
    pub rows: u16,
}

/// ロゴの画像と protocol のキャッシュ（[`ImageCache`] を 1 枚だけ持つ形で使う）．
///
/// ロゴは状態を持たないので，鍵が変わらない限り 1 枚を使い回す．タイトル画面に戻っても作り直さない．
pub struct TitleImageCache {
    images: ImageCache<TitleImageKey>,
}

impl Default for TitleImageCache {
    fn default() -> Self {
        Self::new()
    }
}

impl TitleImageCache {
    pub fn new() -> Self {
        Self { images: ImageCache::new(1) }
    }

    /// これまでに画像と protocol を作った回数．
    pub fn build_count(&self) -> usize {
        self.images.build_count()
    }

    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    pub fn clear(&mut self) {
        self.images.clear();
    }

    /// ロゴの protocol を返す．同じ鍵の protocol があれば作り直さない．
    pub fn protocol(&mut self, detection: &GraphicsDetection, columns: u16, rows: u16) -> Option<&Protocol> {
        self.images.protocol(
            detection,
            Size::new(columns, rows),
            |cell_pixels| TitleImageKey { cell_pixels, columns, rows },
            |cell_pixels| render_logo(cell_pixels, columns, rows),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::graphics::{GraphicsMode, GraphicsReason};
    use term_graphics::image_cache::pixmap_to_image;

    const CELLS: [CellPixels; 4] = [
        CellPixels::new(9, 20),
        CellPixels::new(8, 16),
        CellPixels::new(10, 21),
        CellPixels::new(7, 15),
    ];
    const WIDTHS: [u16; 3] = [MIN_LOGO_COLUMNS, 36, MAX_LOGO_COLUMNS];

    fn inked_in(pixmap: &Pixmap, (left, top, right, bottom): (f32, f32, f32, f32)) -> usize {
        let x0 = left.max(0.0).floor() as u32;
        let x1 = (right.ceil() as u32).min(pixmap.width());
        let y0 = top.max(0.0).floor() as u32;
        let y1 = (bottom.ceil() as u32).min(pixmap.height());
        (y0..y1)
            .flat_map(|y| (x0..x1).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let pixel = pixmap.pixel(x, y).unwrap();
                (pixel.red(), pixel.green(), pixel.blue()) != BG
            })
            .count()
    }

    #[test]
    fn logo_size_is_cells_times_cell_pixels() {
        for cell in CELLS {
            for columns in WIDTHS {
                let pixmap = render_logo(cell, columns, LOGO_ROWS);
                assert_eq!(pixmap.width(), u32::from(columns) * u32::from(cell.width), "{cell:?}");
                assert_eq!(pixmap.height(), 2 * u32::from(cell.height), "{cell:?}");
                assert_eq!(pixmap_to_image(pixmap).dimensions(), logo_pixel_size(cell, columns, LOGO_ROWS));
            }
        }
    }

    #[test]
    fn every_letter_and_both_stones_have_pixels_inside_the_image() {
        for cell in CELLS {
            for columns in WIDTHS {
                let (width, height) = logo_pixel_size(cell, columns, LOGO_ROWS);
                let pixmap = render_logo(cell, columns, LOGO_ROWS);
                let layout = layout_logo(cell, columns, LOGO_ROWS);
                assert_eq!(layout.glyphs.iter().map(|item| item.character).collect::<String>(), LOGO_TEXT);
                for item in &layout.glyphs {
                    assert!(glyph(item.character).is_some(), "the stroke font lacks {}", item.character);
                    let (left, top, right, bottom) = item.ink_box();
                    assert!(left >= -0.01 && right <= width as f32 + 0.01, "{cell:?} {columns} {item:?}");
                    assert!(top >= -0.01 && bottom <= height as f32 + 0.01, "{cell:?} {columns} {item:?}");
                    let inked = inked_in(&pixmap, (item.left, item.top, item.left + item.width, item.top + item.height));
                    assert!(inked > 30, "{cell:?} {columns} letter {} drew {inked} pixels", item.character);
                    let solid = (item.top as u32..(item.top + item.height).ceil() as u32)
                        .flat_map(|y| (item.left as u32..(item.left + item.width).ceil() as u32).map(move |x| (x, y)))
                        .filter(|&(x, y)| {
                            let pixel = pixmap.pixel(x, y).unwrap();
                            (pixel.red(), pixel.green(), pixel.blue()) == item.color
                        })
                        .count();
                    assert!(solid > 5, "{cell:?} {columns} letter {} has {solid} solid pixels", item.character);
                }
                for pair in layout.glyphs.windows(2) {
                    assert!(pair[0].left + pair[0].width < pair[1].left, "{cell:?} {pair:?}");
                }
                for stone in &layout.stones {
                    assert!(
                        stone.cx - stone.radius >= 0.0 && stone.cx + stone.radius <= width as f32,
                        "{cell:?} {stone:?}"
                    );
                    let center = pixmap.pixel(stone.cx as u32, stone.cy as u32).unwrap();
                    assert_eq!(
                        (center.red(), center.green(), center.blue()),
                        super::super::stone_color(stone.stone),
                        "{cell:?} {stone:?}"
                    );
                }
                assert!(layout.stones[0].cx + layout.stones[0].radius < layout.glyphs[0].left);
                assert!(layout.glyphs.last().unwrap().ink_box().2 < layout.stones[1].cx - layout.stones[1].radius);
                assert!(
                    layout.glyphs[0].height > f32::from(cell.height) * 1.1,
                    "{cell:?} {columns} logo is too small"
                );
            }
        }
    }

    #[test]
    fn the_logo_does_not_depend_on_time() {
        let cell = CELLS[0];
        assert_eq!(
            render_logo(cell, MAX_LOGO_COLUMNS, LOGO_ROWS).data(),
            render_logo(cell, MAX_LOGO_COLUMNS, LOGO_ROWS).data()
        );
    }

    #[test]
    fn logo_area_is_centred_on_the_text_logo_rows_and_falls_back_when_narrow() {
        assert_eq!(logo_area(Rect::new(0, 2, 90, 2)), Some(Rect::new(23, 2, 44, 2)));
        assert_eq!(logo_area(Rect::new(0, 2, 40, 2)), Some(Rect::new(2, 2, 36, 2)));
        assert_eq!(logo_area(Rect::new(0, 0, 33, 2)), None);
        assert_eq!(logo_area(Rect::new(0, 0, 34, 2)), Some(Rect::new(2, 0, 30, 2)));
        assert_eq!(logo_area(Rect::new(0, 0, 90, 1)), None);
    }

    #[test]
    fn cache_builds_once_per_key() {
        let mut detection = GraphicsDetection {
            mode: GraphicsMode::Kitty,
            cell_pixels: Some(CELLS[0]),
            reason: GraphicsReason::QueryUnavailable,
        };
        let mut cache = TitleImageCache::new();
        assert!(cache.protocol(&GraphicsDetection::default(), MAX_LOGO_COLUMNS, LOGO_ROWS).is_none());
        assert!(cache.is_empty());
        assert!(cache.protocol(&detection, MAX_LOGO_COLUMNS, LOGO_ROWS).is_some());
        assert!(cache.protocol(&detection, MAX_LOGO_COLUMNS, LOGO_ROWS).is_some());
        assert_eq!(cache.build_count(), 1, "the logo was rebuilt for the same key");
        detection.cell_pixels = Some(CELLS[1]);
        assert!(cache.protocol(&detection, MAX_LOGO_COLUMNS, LOGO_ROWS).is_some());
        assert_eq!(cache.build_count(), 2);
        assert!(cache.protocol(&detection, 36, LOGO_ROWS).is_some());
        assert_eq!(cache.build_count(), 3);
    }

    /// ロゴを PNG に書き出す（目で確かめる用）．`UI_IMAGE_PNG_DIR` に出力先のディレクトリを渡す．
    #[test]
    #[ignore]
    fn logo_png_export() {
        let Some(dir) = std::env::var_os("UI_IMAGE_PNG_DIR") else {
            println!("UI_IMAGE_PNG_DIR is not set; nothing written");
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("logo_9x20.png");
        pixmap_to_image(render_logo(CELLS[0], MAX_LOGO_COLUMNS, LOGO_ROWS)).save(&path).unwrap();
        println!("wrote {}", path.display());
    }
}
