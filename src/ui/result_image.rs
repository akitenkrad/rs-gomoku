//! 結果画面の画像: 最終局面の縮図と，評価の推移（推定）の帯（設計書 §4.1・§4.4）．
//!
//! 縮図は最終局面の小さな盤（木目の色の板と格子）で，石をその色で描き，勝ちの 5 つ（以上）の中心を `DANGER` の線で貫き，
//! 最後の一手の石の中心に相手の色の小さな印を付ける．
//! 帯は 1 手 1 区画で，各手を指した後の局面の推定（`analysis::evaluation_trail`）を
//! «優勢＝表示する側の石の色・互角＝中立の色・劣勢＝相手の石の色» で塗り，悪手の区画の上に指した側の石の色の三角を付ける．
//! 黒石の色は暗い背景では見えないので，帯は盤と同じ木目の色（`BOARD_BG`）の板の上に描く．
//! どちらも大きさは «セル数 × 1 セルの画素数» にぴったり合わせる．
//! [`ResultImageCache`] は «中身＋1 セルの画素数＋セル数» を鍵に，画像と protocol を作り直さずに使い回す．

use ratatui::layout::Size;
use ratatui_image::protocol::Protocol;
use term_graphics::image_cache::ImageCache;
use tiny_skia::{Color, FillRule, LineCap, Paint, PathBuilder, Pixmap, Rect, Stroke, Transform};

use super::{BG, BOARD_BG, DANGER, GRID, Rgb, shade, stone_color};
use crate::analysis::{Standing, TrailPoint};
use crate::game::{Game, Outcome, Side, Stone};
use crate::graphics::{CellPixels, GraphicsDetection};

/// 縮図の幅と高さ（セル）．1 セル 9×20 画素なら 126×140 画素で，15 路の交点の間隔は 8 画素．
pub const MINI_COLUMNS: u16 = 14;
pub const MINI_ROWS: u16 = 7;
/// 帯の高さ（セル）．
pub const BAND_ROWS: u16 = 2;
/// 1 区画の最小の幅（画素）．これより細くなるときは最後の «帯の幅 ÷ 2» 手だけを描く．
pub const MIN_SEGMENT_PIXELS: u32 = 2;
/// 互角の区画の色（黒石・白石・木目のどれとも違う中立の灰青）．
pub const NEUTRAL: Rgb = (112, 120, 150);

/// 同時に持っておく画像（protocol）の数の上限．
const CACHE_LIMIT: usize = 16;

/// 縮図の中身: 盤の大きさ，石，勝ちの交点，最後の一手．
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct MiniScene {
    pub size: usize,
    /// 置かれている石（`row * size + column`）．
    pub stones: Vec<Option<Stone>>,
    /// 勝ちの交点（並べ替え済み）．引き分け・未終局なら空．
    pub winning: Vec<usize>,
    /// 最後の一手の交点．
    pub last_move: Option<usize>,
}

impl MiniScene {
    /// 対局の最終局面から作る．
    pub fn final_position(game: &Game) -> Self {
        let mut winning = match game.outcome() {
            Some(Outcome::Win { cells, .. }) => cells,
            Some(Outcome::Draw) | None => Vec::new(),
        };
        winning.sort_unstable();
        Self {
            size: game.size,
            stones: game.board.clone(),
            winning,
            last_move: game.history.last().map(|&(_, cell)| cell),
        }
    }

    pub fn stone_at(&self, cell: usize) -> Option<Stone> {
        self.stones.get(cell).copied().flatten()
    }
}

/// 縮図の寸法（画素）: 盤の板の左上，交点の間隔，石の半径．
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct MiniGeometry {
    pub left: f32,
    pub top: f32,
    pub pitch: f32,
    pub radius: f32,
    pub size: usize,
}

impl MiniGeometry {
    pub fn new(size: usize, cell: CellPixels, columns: u16, rows: u16) -> Self {
        let width = f32::from(columns) * f32::from(cell.width);
        let height = f32::from(rows) * f32::from(cell.height);
        // 外周の線の外に 0.8 間隔ずつの余白を取り，縦横の短い方に合わせて正方の格子を並べる．
        let pitch = (width / (size as f32 + 0.6)).min(height / (size as f32 + 0.6)).floor().max(3.0);
        let board = pitch * (size as f32 + 0.6);
        Self {
            left: ((width - board) / 2.0).floor(),
            top: ((height - board) / 2.0).floor(),
            pitch,
            radius: (pitch * 0.46).max(1.0),
            size,
        }
    }

    /// 盤の板の一辺（画素）．
    pub fn board_side(&self) -> f32 {
        self.pitch * (self.size as f32 + 0.6)
    }

    /// 交点 `cell` の中心（画素の中心）．
    pub fn center(&self, cell: usize) -> (f32, f32) {
        let (column, row) = (cell % self.size, cell / self.size);
        let margin = (self.pitch * 0.8).floor();
        (
            self.left + margin + self.pitch * column as f32 + 0.5,
            self.top + margin + self.pitch * row as f32 + 0.5,
        )
    }
}

/// 最終局面の縮図を `columns` × `rows` セルの画像に描く．
pub fn render_mini(scene: &MiniScene, cell: CellPixels, columns: u16, rows: u16) -> Pixmap {
    let width = u32::from(columns) * u32::from(cell.width);
    let height = u32::from(rows) * u32::from(cell.height);
    let mut pixmap = Pixmap::new(width.max(1), height.max(1)).expect("nonzero mini dimensions");
    pixmap.fill(color(BG, 255));
    let size = scene.size;
    let geometry = MiniGeometry::new(size, cell, columns, rows);
    let side = geometry.board_side();
    if let Some(rect) = Rect::from_xywh(geometry.left, geometry.top, side, side) {
        pixmap.fill_rect(rect, &solid(BOARD_BG), Transform::identity(), None);
    }
    // 格子（1 画素の線）．
    let (x0, y0) = geometry.center(0);
    let (x1, y1) = geometry.center(size * size - 1);
    for line in 0..size {
        let (cx, cy) = geometry.center(line * size + line);
        if let Some(rect) = Rect::from_xywh(cx.floor(), y0.floor(), 1.0, y1 - y0 + 1.0) {
            pixmap.fill_rect(rect, &solid(GRID), Transform::identity(), None);
        }
        if let Some(rect) = Rect::from_xywh(x0.floor(), cy.floor(), x1 - x0 + 1.0, 1.0) {
            pixmap.fill_rect(rect, &solid(GRID), Transform::identity(), None);
        }
    }
    // 石: 縁（白石は少し暗く）を描き，内側を石の色で塗る．中心の画素は石の色そのまま．
    for index in 0..size * size {
        let Some(stone) = scene.stone_at(index) else {
            continue;
        };
        let (cx, cy) = geometry.center(index);
        let rim = match stone {
            Stone::Black => stone_color(Stone::Black),
            Stone::White => shade(stone_color(Stone::White), -90),
        };
        fill_circle(&mut pixmap, cx, cy, geometry.radius, rim);
        fill_circle(&mut pixmap, cx, cy, (geometry.radius - 1.0).max(0.8), stone_color(stone));
    }
    // 勝ちの線．
    if let (Some(&first), Some(&last)) = (scene.winning.first(), scene.winning.last()) {
        let (x0, y0) = geometry.center(first);
        let (x1, y1) = geometry.center(last);
        let mut builder = PathBuilder::new();
        builder.move_to(x0, y0);
        builder.line_to(x1, y1);
        if let Some(path) = builder.finish() {
            let mut paint = solid(DANGER);
            paint.anti_alias = true;
            let stroke = Stroke {
                width: mini_line_width(geometry.pitch),
                line_cap: LineCap::Round,
                ..Stroke::default()
            };
            pixmap.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
        }
    }
    // 最後の一手: 石の中心に相手の色の小さな印（勝ちの線の上にも見えるように最後に描く）．
    if let Some(last) = scene.last_move
        && let Some(stone) = scene.stone_at(last)
    {
        let (cx, cy) = geometry.center(last);
        fill_circle(&mut pixmap, cx, cy, mini_mark_radius(geometry.pitch), stone_color(stone.other()));
    }
    pixmap
}

/// 縮図の勝ちの線の太さ（画素）．
pub fn mini_line_width(pitch: f32) -> f32 {
    (pitch * 0.32).max(2.5)
}

/// 縮図の最後の一手の印の半径（画素）．
pub fn mini_mark_radius(pitch: f32) -> f32 {
    (pitch * 0.17).max(1.2)
}

fn fill_circle(pixmap: &mut Pixmap, cx: f32, cy: f32, radius: f32, rgb: Rgb) {
    if let Some(path) = PathBuilder::from_circle(cx, cy, radius) {
        let mut paint = solid(rgb);
        paint.anti_alias = true;
        pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

/// 帯の 1 区画の絵．
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct BandSegment {
    /// 区画の色（優勢＝表示する側の石の色・互角＝中立・劣勢＝相手の石の色）．
    pub color: Rgb,
    /// 悪手なら，指した側の石の色（三角の印の色）．
    pub blunder: Option<Rgb>,
}

/// 段階の色: 優勢＝`perspective_stone` の色，互角＝[`NEUTRAL`]，劣勢＝相手の石の色．
pub fn standing_color(standing: Standing, perspective_stone: Stone) -> Rgb {
    match standing {
        Standing::Ahead => stone_color(perspective_stone),
        Standing::Even => NEUTRAL,
        Standing::Behind => stone_color(perspective_stone.other()),
    }
}

/// 帯の値を区画の絵にする．`stone_for` は側の石を返す（先手が黒）．
pub fn band_segments(points: &[TrailPoint], perspective: Side, stone_for: impl Fn(Side) -> Stone) -> Vec<BandSegment> {
    let perspective_stone = stone_for(perspective);
    points
        .iter()
        .map(|point| BandSegment {
            color: standing_color(point.standing, perspective_stone),
            blunder: point.blunder.then(|| stone_color(stone_for(point.mover))),
        })
        .collect()
}

/// 帯をどう切り詰めるか．
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct BandWindow {
    /// 前を省いたか（左端の 1 セルに «…» を出し，画像はその右から始まる）．
    pub ellipsis: bool,
    /// 描く最初の手（0 始まり）．
    pub start: usize,
    /// 画像の幅（セル）．
    pub columns: u16,
}

/// `count` 手を `columns` セルの帯に描くときの切り詰め方．1 区画が 2 px 未満になるなら，
/// 左端の 1 セルを «…» に使い，残りの幅で最後の «帯の幅 ÷ 2» 手だけを描く（rs-fifo-tic-tac-toe と同じ）．
pub fn band_window(count: usize, columns: u16, cell_pixels: CellPixels) -> BandWindow {
    let width = u32::from(columns) * u32::from(cell_pixels.width);
    if count as u64 * u64::from(MIN_SEGMENT_PIXELS) <= u64::from(width) || columns < 2 {
        return BandWindow {
            ellipsis: false,
            start: 0,
            columns,
        };
    }
    let columns = columns - 1;
    let visible = (u32::from(columns) * u32::from(cell_pixels.width) / MIN_SEGMENT_PIXELS) as usize;
    BandWindow {
        ellipsis: true,
        start: count.saturating_sub(visible),
        columns,
    }
}

/// `count` 区画のうち `index` 番目の左右の端（画素．右端は含まない）．
pub fn segment_span(index: usize, count: usize, width: u32) -> (u32, u32) {
    let count = count.max(1) as u64;
    let left = (index as u64 * u64::from(width) / count) as u32;
    let right = ((index as u64 + 1) * u64::from(width) / count) as u32;
    (left, right)
}

/// 帯の画像の縦の配置（画素）: 上の `marker` に悪手の三角，下の `bar` に区画を描く．
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct BandRows {
    pub marker_top: f32,
    pub marker_bottom: f32,
    pub bar_top: f32,
    pub bar_bottom: f32,
}

pub fn band_rows(height: u32) -> BandRows {
    let height = height as f32;
    BandRows {
        marker_top: (height * 0.06).floor(),
        marker_bottom: (height * 0.4).round(),
        bar_top: (height * 0.48).round(),
        bar_bottom: (height * 0.92).round(),
    }
}

/// 評価の推移の帯を `columns` × `rows` セルの画像に描く（木目の色の板の上）．
pub fn render_band(segments: &[BandSegment], cell_pixels: CellPixels, columns: u16, rows: u16) -> Pixmap {
    let width = u32::from(columns) * u32::from(cell_pixels.width);
    let height = u32::from(rows) * u32::from(cell_pixels.height);
    let mut pixmap = Pixmap::new(width.max(1), height.max(1)).expect("nonzero band dimensions");
    pixmap.fill(color(BOARD_BG, 255));
    let layout = band_rows(height);
    let count = segments.len();
    for (index, segment) in segments.iter().enumerate() {
        let (left, right) = segment_span(index, count, width);
        // 区画が広いときは右に 1 px の隙間を空けて区切りを見せる．
        let right = if right - left >= 4 { right - 1 } else { right };
        if right <= left {
            continue;
        }
        if let Some(rect) = Rect::from_ltrb(left as f32, layout.bar_top, right as f32, layout.bar_bottom) {
            pixmap.fill_rect(rect, &solid(segment.color), Transform::identity(), None);
        }
        if let Some(tint) = segment.blunder {
            let center = (left + right) as f32 / 2.0;
            let marker_height = layout.marker_bottom - layout.marker_top;
            let half = (marker_height * 0.6).max(3.0);
            let mut builder = PathBuilder::new();
            builder.move_to(center, layout.marker_top);
            builder.line_to(center + half, layout.marker_bottom);
            builder.line_to(center - half, layout.marker_bottom);
            builder.close();
            if let Some(path) = builder.finish() {
                let mut paint = solid(tint);
                paint.anti_alias = true;
                pixmap.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
            }
        }
    }
    pixmap
}

fn color(rgb: Rgb, alpha: u8) -> Color {
    Color::from_rgba8(rgb.0, rgb.1, rgb.2, alpha)
}

fn solid(rgb: Rgb) -> Paint<'static> {
    let mut paint = Paint {
        anti_alias: false,
        ..Paint::default()
    };
    paint.set_color(color(rgb, 255));
    paint
}

/// 画像のキャッシュ鍵．
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum ResultImageKey {
    Mini {
        scene: MiniScene,
        cell_pixels: CellPixels,
        columns: u16,
        rows: u16,
    },
    Band {
        segments: Vec<BandSegment>,
        cell_pixels: CellPixels,
        columns: u16,
        rows: u16,
    },
}

/// 結果画面の画像と protocol のキャッシュ（[`ImageCache`] を縮図と帯で共有する）．
pub struct ResultImageCache {
    images: ImageCache<ResultImageKey>,
}

impl Default for ResultImageCache {
    fn default() -> Self {
        Self::new()
    }
}

impl ResultImageCache {
    pub fn new() -> Self {
        Self {
            images: ImageCache::new(CACHE_LIMIT),
        }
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

    /// 最終局面の縮図の protocol．
    pub fn mini_protocol(&mut self, detection: &GraphicsDetection, scene: &MiniScene, columns: u16, rows: u16) -> Option<&Protocol> {
        let cell_pixels = self.images.prepare(detection)?.cell_pixels;
        let key = ResultImageKey::Mini {
            scene: scene.clone(),
            cell_pixels,
            columns,
            rows,
        };
        self.images
            .get_or_build(key, Size::new(columns, rows), || render_mini(scene, cell_pixels, columns, rows))
    }

    /// 評価の推移の帯の protocol．
    pub fn band_protocol(&mut self, detection: &GraphicsDetection, segments: &[BandSegment], columns: u16, rows: u16) -> Option<&Protocol> {
        let cell_pixels = self.images.prepare(detection)?.cell_pixels;
        let key = ResultImageKey::Band {
            segments: segments.to_vec(),
            cell_pixels,
            columns,
            rows,
        };
        self.images
            .get_or_build(key, Size::new(columns, rows), || render_band(segments, cell_pixels, columns, rows))
    }
}
