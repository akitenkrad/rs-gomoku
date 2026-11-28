//! 盤を 1 枚の画像に描き，端末の画像プロトコルで置く．
//!
//! 画像の領域は文字の描画（`draw_board`）の交点の格子にぴったり合わせる．1 交点は横 3 セル × 縦 1 セルで，
//! 交点の中心は文字の描画で格子の字（`┼` など）を書くセルの中心に来る（列のラベルの真下）．
//! そのため画像は `origin_x - 1` から横 `3 × 盤の大きさ` セル，`origin_y` から縦 `盤の大きさ` セルになる．
//! 列・行のラベル，枠線，盤のタイトルは文字のまま．
//!
//! 木目の盤（`BOARD_BG` の色調に決定的な木目の濃淡）と格子線（`GRID`）・星は «盤の大きさ＋1 セルの画素数» ごとに
//! 1 回だけ描いて持っておき，石は «種類・置く進み・強調・最後の一手の印» ごとに 1 回だけ小さな画像に描いて重ねる．
//! 交点の間隔は縦横で画素数が違う（9×20 画素なら横 27・縦 20）が，石は真円で，直径は縦の間隔に収まる．
//! 勝ちの 5 つは，文字の描画のような明滅はさせず，5 つの中心を貫く `BOARD_DANGER` の線（端は丸め）と
//! 石の縁の強調で示す（画像を送り直さないため）．
//! [`BoardImageCache`] は «盤の状態・大きさ・選択・ヒント・評価の候補（表示中のみ）・勝ちのセル・最後の一手・
//! 置く進み（量子化）・1 セルの画素数» を鍵に，同じ鍵の画像と protocol を作り直さずに使い回す．

use ratatui::layout::{Rect, Size};
use ratatui_image::protocol::Protocol;
use term_graphics::image_cache::ImageCache;
use tiny_skia::{Color, FillRule, LineCap, LineJoin, Paint, Path, PathBuilder, Pixmap, PremultipliedColorU8, Stroke, Transform};

use super::{BOARD_ACCENT, BOARD_BG, BOARD_DANGER, BOARD_HINT, GRID, Rgb, board_evaluation_color, shade, stone_color};
use crate::app::App;
use crate::game::{Outcome, Stone};
use crate::graphics::{CellPixels, GraphicsDetection};

/// 置く進みを何段に量子化するか（0 が置き始め，この値が置き終わり）．
pub const PLACEMENT_STEPS: u8 = 8;
/// キャッシュに持つ画像の数の上限（置く 1 回分の段と，選択の移動が数回分収まる数）．
const CACHE_LIMIT: usize = 32;
/// 置き始めの石の半径（置き終わりの半径に対する比）．
const PLACEMENT_START_SCALE: f32 = 0.3;
/// 木目の乱数の種（固定）．
const WOOD_SEED: u32 = 0x5EED_6040;

/// 盤の画像の大きさ（セル）．幅は «盤の大きさ × 3»，高さは «盤の大きさ»．
pub const fn board_cells(size: usize) -> (u16, u16) {
    (size as u16 * 3, size as u16)
}

/// 画像の大きさ（画素）．
pub fn board_pixel_size(cell_pixels: CellPixels, size: usize) -> (u32, u32) {
    let (columns, rows) = board_cells(size);
    (
        u32::from(columns) * u32::from(cell_pixels.width),
        u32::from(rows) * u32::from(cell_pixels.height),
    )
}

/// 文字の描画の格子の左上（`origin_x`・`origin_y`）から，画像を置く領域を返す．
pub fn image_rect(origin_x: u16, origin_y: u16, size: usize) -> Rect {
    let (columns, rows) = board_cells(size);
    Rect::new(origin_x.saturating_sub(1), origin_y, columns, rows)
}

/// 置く途中の進み（0〜1）を量子化する．
pub fn placement_step(progress: f32) -> u8 {
    (progress.clamp(0.0, 1.0) * f32::from(PLACEMENT_STEPS)).round() as u8
}

/// 画像 1 枚の中身．
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BoardScene {
    pub size: usize,
    /// 置かれている石（`row * size + column`）．置く途中の石もここに入る．
    pub stones: Vec<Option<Stone>>,
    /// 置く途中の石のセルと量子化した進み（[`PLACEMENT_STEPS`] 未満．置き終わったら `None`）．
    pub placing: Option<(usize, u8)>,
    /// 選択中の交点（見せないときは `None`）．
    pub selected: Option<usize>,
    /// ヒントの交点（並べ替え済み）．
    pub hinted: Vec<usize>,
    /// 評価の候補（交点と印の色）．評価を表示していないときは空．
    pub evaluations: Vec<(usize, Rgb)>,
    /// 勝ちのセル（並べ替え済み）．
    pub winning: Vec<usize>,
    /// 最後の一手．
    pub last_move: Option<usize>,
}

impl BoardScene {
    /// 空の盤．
    pub fn empty(size: usize) -> Self {
        Self {
            size,
            stones: vec![None; size * size],
            placing: None,
            selected: None,
            hinted: Vec::new(),
            evaluations: Vec::new(),
            winning: Vec::new(),
            last_move: None,
        }
    }

    /// アプリの状態から画像の中身を作る．文字の描画（`draw_board`）と同じ条件で選択・ヒント・評価の候補を見せる．
    pub fn from_app(app: &App) -> Self {
        let size = app.game.size;
        let placing = app.placement.as_ref().and_then(|placement| {
            let step = placement_step(placement.progress());
            (step < PLACEMENT_STEPS && app.game.board.get(placement.cell).copied().flatten().is_some()).then_some((placement.cell, step))
        });
        let showing = app.human_can_act() || app.cpu.is_some();
        let mut hinted = app.hint_cells.clone();
        hinted.sort_unstable();
        hinted.dedup();
        let evaluations = if app.show_evaluation {
            app.evaluations
                .iter()
                .filter(|(cell, _)| *cell < app.game.board.len())
                .map(|&(cell, evaluation)| (cell, board_evaluation_color(evaluation)))
                .collect()
        } else {
            Vec::new()
        };
        let outcome = app.display_outcome.clone().or_else(|| app.game.outcome());
        let mut winning = match outcome {
            Some(Outcome::Win { cells, .. }) => cells,
            Some(Outcome::Draw) | None => Vec::new(),
        };
        winning.sort_unstable();
        Self {
            size,
            stones: app.game.board.clone(),
            placing,
            selected: showing.then_some(app.cursor).filter(|&cell| cell < size * size),
            hinted,
            evaluations,
            winning,
            last_move: app.game.history.last().map(|&(_, cell)| cell),
        }
    }

    /// 画像の大きさ（セル）．
    pub fn cells_size(&self) -> (u16, u16) {
        board_cells(self.size)
    }

    /// `cell` の石．
    pub fn stone_at(&self, cell: usize) -> Option<Stone> {
        self.stones.get(cell).copied().flatten()
    }
}

/// 盤の寸法（画素）．
#[derive(Clone, Copy, Debug, PartialEq)]
struct Geometry {
    cw: f32,
    ch: f32,
    size: usize,
    radius: f32,
}

impl Geometry {
    fn new(cell: CellPixels, size: usize) -> Self {
        let (cw, ch) = (f32::from(cell.width), f32::from(cell.height));
        Self {
            cw,
            ch,
            size,
            radius: stone_radius(cell),
        }
    }

    /// 交点の中心が載る画素（整数）．
    fn pixel(&self, cell: usize) -> (i32, i32) {
        let (column, row) = (cell % self.size, cell / self.size);
        (
            ((column as f32 * 3.0 + 1.5) * self.cw).floor() as i32,
            ((row as f32 + 0.5) * self.ch).floor() as i32,
        )
    }

    /// 交点の中心（画素の中心）．
    fn center(&self, cell: usize) -> (f32, f32) {
        let (x, y) = self.pixel(cell);
        (x as f32 + 0.5, y as f32 + 0.5)
    }
}

/// 石の半径（画素）．«整数＋0.5» にして，中心の画素から上下左右へちょうど同じ画素数だけ石の色が続くようにする．
/// 直径は縦の交点の間隔（1 セルの高さ）より小さい．
pub fn stone_radius(cell: CellPixels) -> f32 {
    let (cw, ch) = (f32::from(cell.width), f32::from(cell.height));
    let vertical = (ch / 2.0 - 0.6).floor();
    let horizontal = (cw * 1.5 - 1.0).floor();
    vertical.min(horizontal).max(1.0) + 0.5
}

/// 交点の中心が載る画素（整数）．テストと画像の両方で使う．
pub fn intersection_pixel(cell_pixels: CellPixels, size: usize, cell: usize) -> (u32, u32) {
    let (x, y) = Geometry::new(cell_pixels, size).pixel(cell);
    (x as u32, y as u32)
}

/// 星の交点．奇数の盤なら天元，四隅は端から 3 本目（13 路未満は 2 本目）．19 路以上は辺の中央にも置く．
pub fn star_points(size: usize) -> Vec<usize> {
    let offset = if size >= 13 { 3 } else { 2 };
    if size < 2 * offset + 1 {
        return Vec::new();
    }
    let far = size - 1 - offset;
    let mut lines = vec![offset, far];
    let odd = size % 2 == 1;
    let middle = size / 2;
    let mut points: Vec<usize> = Vec::new();
    for &row in &lines {
        for &column in &lines {
            points.push(row * size + column);
        }
    }
    if odd && size >= 19 {
        lines.push(middle);
        for &line in &[offset, far] {
            points.push(line * size + middle);
            points.push(middle * size + line);
        }
    }
    if odd {
        points.push(middle * size + middle);
    }
    points.sort_unstable();
    points.dedup();
    points
}

fn paint(rgb: Rgb, alpha: u8) -> Paint<'static> {
    let mut paint = Paint::default();
    paint.set_color(Color::from_rgba8(rgb.0, rgb.1, rgb.2, alpha));
    paint.anti_alias = true;
    paint
}

fn fill(pixmap: &mut Pixmap, path: &Path, rgb: Rgb, alpha: u8) {
    pixmap.fill_path(path, &paint(rgb, alpha), FillRule::Winding, Transform::identity(), None);
}

fn stroke(pixmap: &mut Pixmap, path: &Path, rgb: Rgb, alpha: u8, width: f32) {
    let stroke = Stroke {
        width,
        line_cap: LineCap::Round,
        line_join: LineJoin::Round,
        ..Stroke::default()
    };
    pixmap.stroke_path(path, &paint(rgb, alpha), &stroke, Transform::identity(), None);
}

/// 画素の格子にそろえた長方形を塗る（アンチエイリアスなし）．
fn fill_pixels(pixmap: &mut Pixmap, x: i32, y: i32, width: i32, height: i32, rgb: Rgb) {
    if let Some(rect) = tiny_skia::Rect::from_xywh(x as f32, y as f32, width as f32, height as f32) {
        let mut paint = paint(rgb, 255);
        paint.anti_alias = false;
        pixmap.fill_rect(rect, &paint, Transform::identity(), None);
    }
}

fn circle(cx: f32, cy: f32, radius: f32) -> Option<Path> {
    PathBuilder::from_circle(cx, cy, radius.max(0.5))
}

fn oval(cx: f32, cy: f32, rx: f32, ry: f32) -> Option<Path> {
    tiny_skia::Rect::from_xywh(cx - rx, cy - ry, rx * 2.0, ry * 2.0).map(PathBuilder::from_oval)?
}

fn diamond(cx: f32, cy: f32, half: f32) -> Option<Path> {
    let mut builder = PathBuilder::new();
    builder.move_to(cx, cy - half);
    builder.line_to(cx + half, cy);
    builder.line_to(cx, cy + half);
    builder.line_to(cx - half, cy);
    builder.close();
    builder.finish()
}

/// 決定的な乱数（格子点ごとのハッシュ．0〜1）．
fn hash01(seed: u32, x: i32, y: i32) -> f32 {
    let mut h = seed ^ (x as u32).wrapping_mul(0x27d4_eb2d) ^ (y as u32).wrapping_mul(0x1656_67b1);
    h ^= h >> 15;
    h = h.wrapping_mul(0x85eb_ca6b);
    h ^= h >> 13;
    h = h.wrapping_mul(0xc2b2_ae35);
    h ^= h >> 16;
    (h & 0x00ff_ffff) as f32 / 16_777_215.0
}

/// 滑らかな値ノイズ（0〜1）．
fn value_noise(seed: u32, x: f32, y: f32) -> f32 {
    let (x0, y0) = (x.floor(), y.floor());
    let (tx, ty) = (x - x0, y - y0);
    let (sx, sy) = (tx * tx * (3.0 - 2.0 * tx), ty * ty * (3.0 - 2.0 * ty));
    let (ix, iy) = (x0 as i32, y0 as i32);
    let a = hash01(seed, ix, iy);
    let b = hash01(seed, ix + 1, iy);
    let c = hash01(seed, ix, iy + 1);
    let d = hash01(seed, ix + 1, iy + 1);
    let top = a + (b - a) * sx;
    let bottom = c + (d - c) * sx;
    top + (bottom - top) * sy
}

/// 木目の盤と格子線・星を描く（石・印は描かない）．大きさは «セル数 × 1 セルの画素数» にぴったり合う．
pub fn render_board_base(cell: CellPixels, size: usize) -> Pixmap {
    let (width, height) = board_pixel_size(cell, size);
    let mut pixmap = Pixmap::new(width.max(1), height.max(1)).expect("nonzero board image dimensions");
    let geometry = Geometry::new(cell, size);

    // 木目: 横に流れる年輪の縞を，ゆっくりした値ノイズで揺らす．細かい繊維の筋を足す．
    // 色は BOARD_BG の各成分に同じ倍率を掛けるので，色相は変わらない．
    let (base_r, base_g, base_b) = (f32::from(BOARD_BG.0), f32::from(BOARD_BG.1), f32::from(BOARD_BG.2));
    let scale = geometry.ch / 20.0;
    let pixels = pixmap.pixels_mut();
    for y in 0..height {
        let fy = y as f32 / scale;
        for x in 0..width {
            let fx = x as f32 / scale;
            let warp = value_noise(WOOD_SEED, fx / 90.0, fy / 40.0) * 26.0 + value_noise(WOOD_SEED ^ 0x9e37, fx / 23.0, fy / 11.0) * 5.0;
            let ring = ((fy + warp) * 0.42).sin() * 0.5 + 0.5;
            let fibre = value_noise(WOOD_SEED ^ 0x7f4a, fx / 9.0, fy * 1.3);
            let factor = 1.04 - ring.powi(3) * 0.12 + (fibre - 0.5) * 0.06;
            let channel = |value: f32| (value * factor).round().clamp(0.0, 255.0) as u8;
            if let Some(color) = PremultipliedColorU8::from_rgba(channel(base_r), channel(base_g), channel(base_b), 255) {
                pixels[(y * width + x) as usize] = color;
            }
        }
    }

    // 格子線: 交点の中心の画素を通る 1 画素の線．外周は外側へ 1 画素足して太くする．
    if size >= 2 {
        let line = (geometry.ch / 28.0).floor().max(0.0) as i32;
        let (left, top) = geometry.pixel(0);
        let (right, bottom) = geometry.pixel(size * size - 1);
        for index in 0..size {
            let (x, _) = geometry.pixel(index);
            let (_, y) = geometry.pixel(index * size);
            fill_pixels(&mut pixmap, x - line, top, 1 + 2 * line, bottom - top + 1, GRID);
            fill_pixels(&mut pixmap, left, y - line, right - left + 1, 1 + 2 * line, GRID);
        }
        fill_pixels(&mut pixmap, left - 1 - line, top - 1 - line, 1, bottom - top + 3 + 2 * line, GRID);
        fill_pixels(&mut pixmap, right + 1 + line, top - 1 - line, 1, bottom - top + 3 + 2 * line, GRID);
        fill_pixels(&mut pixmap, left - 1 - line, top - 1 - line, right - left + 3 + 2 * line, 1, GRID);
        fill_pixels(&mut pixmap, left - 1 - line, bottom + 1 + line, right - left + 3 + 2 * line, 1, GRID);
    }

    // 星．
    let star = (geometry.ch * 0.11).max(1.6);
    for cell_index in star_points(size) {
        let (cx, cy) = geometry.center(cell_index);
        if let Some(path) = circle(cx, cy, star) {
            fill(&mut pixmap, &path, GRID, 255);
        }
    }
    pixmap
}

/// 石を 1 つ描く．弱い影（右下へずらした半透明の丸）を敷き，縁を少し暗く，左上に光沢を付ける．
/// 中心の画素は `stone_color` の色そのままになる．
pub(super) fn draw_stone(pixmap: &mut Pixmap, cx: f32, cy: f32, radius: f32, stone: Stone, shadow: bool) {
    let base = stone_color(stone);
    if shadow {
        let offset = (radius * 0.12).max(1.0);
        if let Some(path) = circle(cx + offset * 0.6, cy + offset, radius + 0.6) {
            fill(pixmap, &path, (0, 0, 0), 70);
        }
    }
    let (rim, highlight, highlight_alpha) = match stone {
        Stone::Black => ((4, 4, 6), (150, 150, 158), 150),
        Stone::White => (shade(base, -40), (255, 255, 255), 230),
    };
    if let Some(path) = circle(cx, cy, radius) {
        fill(pixmap, &path, rim, 255);
    }
    if let Some(path) = circle(cx - radius * 0.04, cy - radius * 0.06, radius * 0.86) {
        fill(pixmap, &path, base, 255);
    }
    if let Some(path) = oval(cx - radius * 0.3, cy - radius * 0.42, radius * 0.34, radius * 0.2) {
        fill(pixmap, &path, highlight, highlight_alpha);
    }
}

/// 交点 1 つ分の石の小さな画像の見た目．
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct SpriteKey {
    stone: Stone,
    /// 置く進み（[`PLACEMENT_STEPS`] が置き終わり）．
    step: u8,
    winning: bool,
    last_move: bool,
}

/// 石 1 つ分の小さな画像（背景は透明）．
struct Sprite {
    pixmap: Pixmap,
    /// 中心の画素から小さな画像の左上までの距離（画素）．
    half: i32,
}

impl Sprite {
    fn new(radius: f32, key: SpriteKey) -> Self {
        let half = (radius + 4.0).ceil() as i32;
        let side = (half * 2 + 1) as u32;
        let mut pixmap = Pixmap::new(side, side).expect("nonzero sprite dimensions");
        let (cx, cy) = (half as f32 + 0.5, half as f32 + 0.5);
        let scale = PLACEMENT_START_SCALE + (1.0 - PLACEMENT_START_SCALE) * f32::from(key.step) / f32::from(PLACEMENT_STEPS);
        let radius = radius * scale.min(1.0);
        draw_stone(&mut pixmap, cx, cy, radius, key.stone, true);
        if key.winning {
            let width = (radius * 0.22).max(2.0);
            if let Some(path) = circle(cx, cy, radius - width / 2.0) {
                stroke(&mut pixmap, &path, BOARD_DANGER, 255, width);
            }
        }
        if key.last_move
            && let Some(path) = circle(cx, cy, (radius * 0.24).max(1.8))
        {
            fill(&mut pixmap, &path, stone_color(key.stone.other()), 255);
        }
        Self { pixmap, half }
    }

    /// 中心の画素が `(x, y)` になるように重ねる（premultiplied の source-over）．
    fn blend_onto(&self, target: &mut Pixmap, x: i32, y: i32) {
        let (left, top) = (x - self.half, y - self.half);
        let (target_width, target_height) = (target.width() as i32, target.height() as i32);
        let side = self.pixmap.width() as i32;
        let source = self.pixmap.pixels();
        let destination = target.pixels_mut();
        for sy in 0..side {
            let ty = top + sy;
            if !(0..target_height).contains(&ty) {
                continue;
            }
            for sx in 0..side {
                let tx = left + sx;
                if !(0..target_width).contains(&tx) {
                    continue;
                }
                let over = source[(sy * side + sx) as usize];
                let alpha = over.alpha();
                if alpha == 0 {
                    continue;
                }
                let index = (ty * target_width + tx) as usize;
                if alpha == 255 {
                    destination[index] = over;
                    continue;
                }
                let under = destination[index];
                let keep = 255 - u16::from(alpha);
                let mix = |o: u8, u: u8| (u16::from(o) + (u16::from(u) * keep + 127) / 255).min(255) as u8;
                let alpha = mix(alpha, under.alpha());
                // premultiplied なので色は不透明度を超えない（丸めの誤差を抑える）．
                let blended = PremultipliedColorU8::from_rgba(
                    mix(over.red(), under.red()).min(alpha),
                    mix(over.green(), under.green()).min(alpha),
                    mix(over.blue(), under.blue()).min(alpha),
                    alpha,
                );
                if let Some(blended) = blended {
                    destination[index] = blended;
                }
            }
        }
    }
}

/// 盤の画像を描く道具．木目の盤と石の小さな画像を持っておき，次の画像で使い回す．
#[derive(Default)]
pub struct BoardRenderer {
    base: Option<((usize, CellPixels), Pixmap)>,
    sprite_cell: Option<CellPixels>,
    sprites: Vec<(SpriteKey, Sprite)>,
    base_builds: usize,
}

impl BoardRenderer {
    pub fn new() -> Self {
        Self::default()
    }

    /// 木目の盤（格子・星を含む）を描いた回数．
    pub fn base_builds(&self) -> usize {
        self.base_builds
    }

    fn base(&mut self, cell: CellPixels, size: usize) -> &Pixmap {
        if self.base.as_ref().is_none_or(|(key, _)| *key != (size, cell)) {
            self.base = Some(((size, cell), render_board_base(cell, size)));
            self.base_builds += 1;
        }
        &self.base.as_ref().expect("base was just built").1
    }

    fn sprite(&mut self, radius: f32, cell: CellPixels, key: SpriteKey) -> &Sprite {
        if self.sprite_cell != Some(cell) {
            self.sprites.clear();
            self.sprite_cell = Some(cell);
        }
        let index = match self.sprites.iter().position(|(existing, _)| *existing == key) {
            Some(index) => index,
            None => {
                self.sprites.push((key, Sprite::new(radius, key)));
                self.sprites.len() - 1
            }
        };
        &self.sprites[index].1
    }

    /// 盤を 1 枚の画像に描く．大きさは «セル数 × 1 セルの画素数» にぴったり合う．
    pub fn render(&mut self, scene: &BoardScene, cell: CellPixels) -> Pixmap {
        let size = scene.size;
        let mut pixmap = self.base(cell, size).clone();
        let geometry = Geometry::new(cell, size);
        let radius = geometry.radius;

        // 石．同じ見た目の石は 1 度だけ小さな画像に描き，各交点へ重ねる．
        for index in 0..scene.stones.len().min(size * size) {
            let Some(stone) = scene.stones[index] else {
                continue;
            };
            let step = match scene.placing {
                Some((placing, step)) if placing == index => step.min(PLACEMENT_STEPS),
                _ => PLACEMENT_STEPS,
            };
            let key = SpriteKey {
                stone,
                step,
                winning: scene.winning.contains(&index),
                last_move: scene.last_move == Some(index),
            };
            let (x, y) = geometry.pixel(index);
            self.sprite(radius, cell, key).blend_onto(&mut pixmap, x, y);
        }

        // 評価の候補: 空いた交点に小さな塗りの菱形（ヒントの交点はヒントの印を優先）．
        for &(index, color) in &scene.evaluations {
            if index >= size * size || scene.stone_at(index).is_some() || scene.hinted.contains(&index) {
                continue;
            }
            let (cx, cy) = geometry.center(index);
            if let Some(path) = diamond(cx, cy, radius * 0.6) {
                fill(&mut pixmap, &path, color, 255);
            }
        }

        // ヒント: 空いた交点に菱形の輪郭．
        let mark_width = (radius * 0.26).max(2.5);
        for &index in &scene.hinted {
            if index >= size * size || scene.stone_at(index).is_some() {
                continue;
            }
            let (cx, cy) = geometry.center(index);
            if let Some(path) = diamond(cx, cy, radius * 0.85) {
                stroke(&mut pixmap, &path, BOARD_HINT, 255, mark_width);
            }
        }

        // 選択中の交点: 四隅のかぎ括弧（石があってもなくても見える）．
        if let Some(index) = scene.selected.filter(|&index| index < size * size) {
            let (x, y) = geometry.pixel(index);
            let reach = radius.floor() as i32;
            let arm = (radius * 0.55).round().max(3.0) as i32;
            let thick = (radius / 5.0).round().clamp(2.0, 4.0) as i32;
            for (sx, sy) in [(-1, -1), (1, -1), (-1, 1), (1, 1)] {
                let corner_x = x + sx * reach;
                let corner_y = y + sy * reach;
                let (hx, vy) = (
                    if sx < 0 { corner_x } else { corner_x - arm + 1 },
                    if sy < 0 { corner_y } else { corner_y - arm + 1 },
                );
                let (tx, ty) = (
                    if sx < 0 { corner_x } else { corner_x - thick + 1 },
                    if sy < 0 { corner_y } else { corner_y - thick + 1 },
                );
                fill_pixels(&mut pixmap, hx, ty, arm, thick, BOARD_ACCENT);
                fill_pixels(&mut pixmap, tx, vy, thick, arm, BOARD_ACCENT);
            }
        }

        // 勝ちの線: 5 つの中心を貫く BOARD_DANGER の線（端は丸め）．
        if let (Some(&first), Some(&last)) = (scene.winning.first(), scene.winning.last()) {
            let (x0, y0) = geometry.center(first);
            let (x1, y1) = geometry.center(last);
            let mut builder = PathBuilder::new();
            builder.move_to(x0, y0);
            builder.line_to(x1, y1);
            if let Some(path) = builder.finish() {
                let width = (radius * 0.45).max(3.0);
                stroke(&mut pixmap, &path, shade(BOARD_DANGER, -60), 150, width + 3.0);
                stroke(&mut pixmap, &path, BOARD_DANGER, 255, width);
            }
        }
        pixmap
    }
}

/// 盤を 1 枚の画像に描く（持っておく物なしに，毎回すべて描く）．
pub fn render_board(scene: &BoardScene, cell: CellPixels) -> Pixmap {
    BoardRenderer::new().render(scene, cell)
}

/// 画像のキャッシュ鍵．
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub struct BoardImageKey {
    pub scene: BoardScene,
    pub cell_pixels: CellPixels,
}

/// 盤の画像と protocol のキャッシュ．
pub struct BoardImageCache {
    images: ImageCache<BoardImageKey>,
    renderer: BoardRenderer,
}

impl Default for BoardImageCache {
    fn default() -> Self {
        Self::new()
    }
}

impl BoardImageCache {
    pub fn new() -> Self {
        Self {
            images: ImageCache::new(CACHE_LIMIT),
            renderer: BoardRenderer::new(),
        }
    }

    /// これまでに画像と protocol を作った回数．
    pub fn build_count(&self) -> usize {
        self.images.build_count()
    }

    /// 木目の盤を描いた回数．
    pub fn base_builds(&self) -> usize {
        self.renderer.base_builds()
    }

    pub fn len(&self) -> usize {
        self.images.len()
    }

    pub fn is_empty(&self) -> bool {
        self.images.is_empty()
    }

    /// `key` の画像を持っているか．
    pub fn contains(&self, key: &BoardImageKey) -> bool {
        self.images.contains(key)
    }

    pub fn clear(&mut self) {
        self.images.clear();
    }

    /// 盤の protocol を返す．同じ鍵の protocol があれば作り直さない．
    pub fn protocol(&mut self, detection: &GraphicsDetection, scene: &BoardScene) -> Option<&Protocol> {
        let (columns, rows) = scene.cells_size();
        let renderer = &mut self.renderer;
        self.images.protocol(
            detection,
            Size::new(columns, rows),
            |cell_pixels| BoardImageKey {
                scene: scene.clone(),
                cell_pixels,
            },
            |cell_pixels| renderer.render(scene, cell_pixels),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::game::{DEFAULT_BOARD_SIZE, Game, MAX_BOARD_SIZE, MIN_BOARD_SIZE, Rule, Side};
    use crate::graphics::{GraphicsMode, GraphicsReason};
    use crate::search::Evaluation;
    use std::time::Instant;
    use term_graphics::image_cache::pixmap_to_image;

    const CELL: CellPixels = CellPixels::new(9, 20);
    const CELLS: [CellPixels; 4] = [CELL, CellPixels::new(8, 16), CellPixels::new(10, 21), CellPixels::new(7, 15)];
    const SIZES: [usize; 3] = [MIN_BOARD_SIZE, DEFAULT_BOARD_SIZE, MAX_BOARD_SIZE];

    fn rgb_at(pixmap: &Pixmap, x: u32, y: u32) -> Rgb {
        let pixel = pixmap.pixel(x, y).expect("pixel inside the image");
        (pixel.red(), pixel.green(), pixel.blue())
    }

    fn center_rgb(pixmap: &Pixmap, cell: CellPixels, size: usize, index: usize) -> Rgb {
        let (x, y) = intersection_pixel(cell, size, index);
        rgb_at(pixmap, x, y)
    }

    /// 交点のまわり（縦 1 セル × 横 3 セル）の画素．
    fn around(pixmap: &Pixmap, cell: CellPixels, size: usize, index: usize) -> Vec<Rgb> {
        let (cw, ch) = (u32::from(cell.width), u32::from(cell.height));
        let (column, row) = ((index % size) as u32, (index / size) as u32);
        let (x0, y0) = (column * 3 * cw, row * ch);
        (y0..y0 + ch)
            .flat_map(|y| (x0..x0 + 3 * cw).map(move |x| (x, y)))
            .map(|(x, y)| rgb_at(pixmap, x, y))
            .collect()
    }

    fn all_pixels(pixmap: &Pixmap) -> Vec<Rgb> {
        pixmap.pixels().iter().map(|p| (p.red(), p.green(), p.blue())).collect()
    }

    /// 石の色の画素か（石は無彩色，木目・格子は色味がある）．
    fn stone_like(rgb: Rgb) -> bool {
        let max = rgb.0.max(rgb.1).max(rgb.2);
        let min = rgb.0.min(rgb.1).min(rgb.2);
        max - min < 20
    }

    fn scene_from_game(game: &Game) -> BoardScene {
        let mut scene = BoardScene::empty(game.size);
        scene.stones = game.board.clone();
        scene.last_move = game.history.last().map(|&(_, cell)| cell);
        scene
    }

    fn some_stones(size: usize) -> BoardScene {
        let mut scene = BoardScene::empty(size);
        for (index, cell) in [0, size + 1, 2 * size + 3, size * size - 1, (size / 2) * size + size / 2]
            .into_iter()
            .enumerate()
        {
            scene.stones[cell] = Some(if index % 2 == 0 { Stone::Black } else { Stone::White });
        }
        scene
    }

    #[test]
    fn image_size_is_cells_times_cell_pixels_for_every_board_size() {
        for cell in CELLS {
            for size in SIZES {
                let pixmap = render_board(&BoardScene::empty(size), cell);
                let (columns, rows) = board_cells(size);
                assert_eq!((columns, rows), (size as u16 * 3, size as u16));
                assert_eq!(pixmap.width(), u32::from(columns) * u32::from(cell.width), "{cell:?} {size}");
                assert_eq!(pixmap.height(), u32::from(rows) * u32::from(cell.height), "{cell:?} {size}");
                assert_eq!(pixmap_to_image(pixmap).dimensions(), board_pixel_size(cell, size));
            }
        }
    }

    #[test]
    fn stones_have_their_colour_at_the_centre_and_empty_intersections_do_not() {
        for cell in CELLS {
            for size in SIZES {
                let scene = some_stones(size);
                let pixmap = render_board(&scene, cell);
                for index in 0..size * size {
                    let centre = center_rgb(&pixmap, cell, size, index);
                    match scene.stone_at(index) {
                        Some(stone) => assert_eq!(centre, stone_color(stone), "{cell:?} {size} {index}"),
                        None => {
                            let pixels = around(&pixmap, cell, size, index);
                            for stone in [Stone::Black, Stone::White] {
                                assert!(!pixels.contains(&stone_color(stone)), "{cell:?} {size} {index} {stone:?}");
                            }
                            assert!(!stone_like(centre), "{cell:?} {size} {index}: {centre:?}");
                        }
                    }
                }
            }
        }
    }

    #[test]
    fn stones_are_true_circles() {
        for cell in CELLS {
            let size = DEFAULT_BOARD_SIZE;
            let scene = some_stones(size);
            let pixmap = render_board(&scene, cell);
            let radius = stone_radius(cell);
            assert!(radius * 2.0 < f32::from(cell.height), "{cell:?} the stone does not fit the row spacing");
            for index in (0..size * size).filter(|&index| scene.stone_at(index).is_some()) {
                let (x, y) = intersection_pixel(cell, size, index);
                let reach = |dx: i32, dy: i32| {
                    let mut steps = 0;
                    loop {
                        let (px, py) = (x as i32 + dx * (steps + 1), y as i32 + dy * (steps + 1));
                        if px < 0 || py < 0 || px >= pixmap.width() as i32 || py >= pixmap.height() as i32 {
                            break;
                        }
                        if !stone_like(rgb_at(&pixmap, px as u32, py as u32)) {
                            break;
                        }
                        steps += 1;
                    }
                    steps
                };
                let reaches = [reach(1, 0), reach(-1, 0), reach(0, 1), reach(0, -1)];
                assert!(reaches.iter().all(|&r| r == reaches[0]), "{cell:?} {index}: {reaches:?}");
                assert_eq!(reaches[0], radius.floor() as i32, "{cell:?} {index}");
            }
        }
    }

    #[test]
    fn the_last_move_has_a_mark_of_the_other_colour() {
        for cell in CELLS {
            let size = DEFAULT_BOARD_SIZE;
            let mut scene = some_stones(size);
            let (black, white) = (0, size + 1);
            scene.last_move = Some(white);
            let pixmap = render_board(&scene, cell);
            assert_eq!(center_rgb(&pixmap, cell, size, white), stone_color(Stone::Black));
            assert_eq!(center_rgb(&pixmap, cell, size, black), stone_color(Stone::Black));
            scene.last_move = Some(black);
            let pixmap = render_board(&scene, cell);
            assert_eq!(center_rgb(&pixmap, cell, size, black), stone_color(Stone::White));
            assert_eq!(center_rgb(&pixmap, cell, size, white), stone_color(Stone::White));
        }
    }

    #[test]
    fn selection_hint_and_evaluation_marks_have_their_colours() {
        for cell in CELLS {
            let size = DEFAULT_BOARD_SIZE;
            let mut scene = BoardScene::empty(size);
            let plain = all_pixels(&render_board(&scene, cell));
            let (selected, hinted, candidate) = (16, 50, 100);
            let candidate_color = board_evaluation_color(Evaluation::Score(30));
            scene.selected = Some(selected);
            scene.hinted = vec![hinted];
            scene.evaluations = vec![(candidate, candidate_color)];
            let pixmap = render_board(&scene, cell);
            for index in 0..size * size {
                let pixels = around(&pixmap, cell, size, index);
                assert_eq!(pixels.contains(&BOARD_ACCENT), index == selected, "{cell:?} accent at {index}");
                assert_eq!(pixels.contains(&BOARD_HINT), index == hinted, "{cell:?} hint at {index}");
                assert_eq!(pixels.contains(&candidate_color), index == candidate, "{cell:?} candidate at {index}");
            }
            for color in [BOARD_ACCENT, BOARD_HINT, candidate_color] {
                assert!(!plain.contains(&color), "{cell:?} {color:?} on the plain board");
            }
            // 評価を表示していないとき（候補が空）は印が無い．
            scene.evaluations.clear();
            assert!(!all_pixels(&render_board(&scene, cell)).contains(&candidate_color));
        }
    }

    fn won_game() -> Game {
        let size = DEFAULT_BOARD_SIZE;
        let mut game = Game::new(size, Rule::Freestyle, Side::Human);
        // 黒が右下がりの斜めに 5 つ．
        for (black, white) in [(16, 0), (32, 1), (48, 2), (64, 3)] {
            game.play(black).unwrap();
            game.play(white).unwrap();
        }
        game.play(80).unwrap();
        game
    }

    #[test]
    fn winning_line_is_danger_through_the_five_centres() {
        let game = won_game();
        let Some(Outcome::Win { cells, .. }) = game.outcome() else {
            panic!("no win");
        };
        for cell in CELLS {
            let size = game.size;
            let mut scene = scene_from_game(&game);
            let plain = render_board(&scene, cell);
            scene.winning = cells.clone();
            scene.winning.sort_unstable();
            assert_eq!(scene.winning.len(), 5);
            let pixmap = render_board(&scene, cell);
            for &index in &scene.winning {
                assert_eq!(center_rgb(&pixmap, cell, size, index), BOARD_DANGER, "{cell:?} centre of {index}");
            }
            for pair in scene.winning.windows(2) {
                let (a, b) = (intersection_pixel(cell, size, pair[0]), intersection_pixel(cell, size, pair[1]));
                assert_eq!(
                    rgb_at(&pixmap, (a.0 + b.0) / 2, (a.1 + b.1) / 2),
                    BOARD_DANGER,
                    "{cell:?} between {pair:?}"
                );
            }
            assert!(!all_pixels(&plain).contains(&BOARD_DANGER), "{cell:?}");
            // 勝ちでない石は縁が強調されない．
            assert!(!around(&pixmap, cell, size, 1).contains(&BOARD_DANGER), "{cell:?}");
        }
    }

    #[test]
    fn placement_progress_changes_pixels_and_key_and_the_same_state_keeps_the_key() {
        let size = DEFAULT_BOARD_SIZE;
        let target = 7 * size + 7;
        let mut start = BoardScene::empty(size);
        start.stones[target] = Some(Stone::Black);
        start.placing = Some((target, placement_step(0.0)));
        let mut end = start.clone();
        end.placing = (placement_step(1.0) < PLACEMENT_STEPS).then_some((target, placement_step(1.0)));
        assert_eq!(end.placing, None, "a finished placement is drawn as a placed stone");
        assert_ne!(render_board(&start, CELL).data(), render_board(&end, CELL).data());
        let key = |scene: &BoardScene| BoardImageKey {
            scene: scene.clone(),
            cell_pixels: CELL,
        };
        assert_ne!(key(&start), key(&end));
        assert_eq!(key(&start), key(&start.clone()));
        assert_eq!(placement_step(0.49), placement_step(0.51), "nearby progress shares one image");
        // 置き始めは小さいので，中心から半径の 7 割ほど離れた所には石の色が無い．
        let (x, y) = intersection_pixel(CELL, size, target);
        let off = (stone_radius(CELL) * 0.7) as u32;
        let small = render_board(&start, CELL);
        let large = render_board(&end, CELL);
        assert_eq!(rgb_at(&small, x, y), stone_color(Stone::Black));
        assert!(!stone_like(rgb_at(&small, x + off, y)));
        assert!(stone_like(rgb_at(&large, x + off, y)));
    }

    #[test]
    fn star_points_follow_the_board_size() {
        let s15 = star_points(15);
        assert_eq!(s15, vec![3 * 15 + 3, 3 * 15 + 11, 7 * 15 + 7, 11 * 15 + 3, 11 * 15 + 11]);
        assert_eq!(star_points(19).len(), 9);
        assert_eq!(star_points(7), vec![2 * 7 + 2, 2 * 7 + 4, 3 * 7 + 3, 4 * 7 + 2, 4 * 7 + 4]);
        assert_eq!(star_points(8).len(), 4, "an even board has no centre point");
        for size in MIN_BOARD_SIZE..=MAX_BOARD_SIZE {
            for point in star_points(size) {
                assert!(point < size * size);
            }
        }
        // 星は GRID の色で，空の交点の中心に出る．
        let pixmap = render_board(&BoardScene::empty(15), CELL);
        let (x, y) = intersection_pixel(CELL, 15, 7 * 15 + 7);
        assert_eq!(rgb_at(&pixmap, x + 1, y + 1), GRID);
        let (x, y) = intersection_pixel(CELL, 15, 7 * 15 + 6);
        assert_ne!(rgb_at(&pixmap, x + 1, y + 1), GRID);
    }

    #[test]
    fn the_wood_board_is_deterministic_and_built_once_per_size() {
        assert_eq!(render_board_base(CELL, 15).data(), render_board_base(CELL, 15).data());
        let mut renderer = BoardRenderer::new();
        let scene = some_stones(15);
        let first = renderer.render(&scene, CELL);
        let second = renderer.render(&scene, CELL);
        assert_eq!(first.data(), second.data());
        assert_eq!(first.data(), render_board(&scene, CELL).data(), "the cached parts change the image");
        assert_eq!(renderer.base_builds(), 1);
        renderer.render(&some_stones(9), CELL);
        renderer.render(&some_stones(9), CellPixels::new(8, 16));
        assert_eq!(renderer.base_builds(), 3);
    }

    #[test]
    fn scene_from_app_follows_the_game() {
        let mut app = App::new(15, Rule::Freestyle);
        app.first = Side::Human;
        app.start();
        app.cursor = 20;
        app.hint_cells = vec![30, 10];
        app.show_evaluation = true;
        app.evaluations = vec![(40, Evaluation::Score(5))];
        assert!(app.human_can_act());
        let scene = BoardScene::from_app(&app);
        assert_eq!(scene.selected, Some(20));
        assert_eq!(scene.hinted, vec![10, 30]);
        assert_eq!(scene.evaluations, vec![(40, board_evaluation_color(Evaluation::Score(5)))]);
        assert_eq!(scene, BoardScene::from_app(&app));
        app.show_evaluation = false;
        assert!(BoardScene::from_app(&app).evaluations.is_empty(), "candidates are keyed only while shown");
    }

    #[test]
    fn cache_builds_once_per_key() {
        let mut detection = GraphicsDetection {
            mode: GraphicsMode::Kitty,
            cell_pixels: Some(CELL),
            reason: GraphicsReason::QueryUnavailable,
        };
        let mut cache = BoardImageCache::new();
        let one = some_stones(15);
        assert!(cache.protocol(&GraphicsDetection::default(), &one).is_none());
        assert_eq!(cache.build_count(), 0);
        assert!(cache.protocol(&detection, &one).is_some());
        assert!(cache.protocol(&detection, &one.clone()).is_some());
        assert_eq!(cache.build_count(), 1, "rebuilt for the same scene");
        let mut two = one.clone();
        two.selected = Some(1);
        assert!(cache.protocol(&detection, &two).is_some());
        assert_eq!(cache.build_count(), 2);
        assert_eq!(cache.base_builds(), 1, "the wood board was redrawn for the same size");
        detection.cell_pixels = Some(CELLS[1]);
        assert!(cache.protocol(&detection, &two).is_some());
        assert_eq!((cache.build_count(), cache.len()), (3, 1));
    }

    fn full_scene() -> BoardScene {
        let size = DEFAULT_BOARD_SIZE;
        let mut scene = BoardScene::empty(size);
        for index in 0..size * size {
            let (row, column) = (index / size, index % size);
            scene.stones[index] = Some(if (row + column / 2) % 2 == 0 { Stone::Black } else { Stone::White });
        }
        scene.selected = Some(3);
        scene.last_move = Some(100);
        scene
    }

    /// 盤の画像を PNG に書き出す（目で確かめる用）．`UI_IMAGE_PNG_DIR` に出力先のディレクトリを渡す．
    #[test]
    #[ignore]
    fn board_image_png_export() {
        let Some(dir) = std::env::var_os("UI_IMAGE_PNG_DIR") else {
            println!("UI_IMAGE_PNG_DIR is not set; nothing written");
            return;
        };
        let dir = std::path::PathBuf::from(dir);
        std::fs::create_dir_all(&dir).unwrap();
        let size = DEFAULT_BOARD_SIZE;

        let mut game = Game::new(size, Rule::Freestyle, Side::Human);
        for cell in [112, 113, 97, 127, 98, 82] {
            game.play(cell).unwrap();
        }
        let mut play = scene_from_game(&game);
        play.selected = Some(96);
        play.hinted = vec![83];
        play.evaluations = vec![
            (111, board_evaluation_color(Evaluation::Win(3))),
            (128, board_evaluation_color(Evaluation::Score(40))),
            (126, board_evaluation_color(Evaluation::Score(-20))),
            (67, board_evaluation_color(Evaluation::Loss(4))),
        ];

        let mut placing = scene_from_game(&game);
        placing.placing = Some((82, placement_step(0.4)));

        let won = won_game();
        let mut win = scene_from_game(&won);
        if let Some(Outcome::Win { cells, .. }) = won.outcome() {
            win.winning = cells;
            win.winning.sort_unstable();
        }

        let mut small_game = Game::new(MIN_BOARD_SIZE, Rule::Freestyle, Side::Human);
        for cell in [24, 25, 17, 31] {
            small_game.play(cell).unwrap();
        }
        let mut small = scene_from_game(&small_game);
        small.selected = Some(23);

        for (name, scene) in [
            ("board_play_9x20.png", play),
            ("board_placing_9x20.png", placing),
            ("board_win_9x20.png", win),
            ("board_small_9x20.png", small),
            ("board_full_9x20.png", full_scene()),
        ] {
            let path = dir.join(name);
            pixmap_to_image(render_board(&scene, CELL)).save(&path).unwrap();
            println!("wrote {}", path.display());
        }
    }

    /// 盤の画像 1 回の作成時間（1 セル 9×20 画素，15×15）．石で埋まった状態と置く途中．release で 2 ms 以内．
    /// 木目の盤と石の小さな画像は，実際の描画と同じく前の画像から使い回す．
    #[test]
    #[ignore]
    fn board_image_render_time() {
        let full = full_scene();
        let mut placing = full.clone();
        placing.placing = Some((112, placement_step(0.5)));
        placing.last_move = Some(112);
        let mut renderer = BoardRenderer::new();
        for (name, scene) in [("full", full), ("placing", placing)] {
            let runs = 300_u32;
            for _ in 0..20 {
                std::hint::black_box(renderer.render(&scene, CELL));
            }
            let started = Instant::now();
            for _ in 0..runs {
                std::hint::black_box(pixmap_to_image(renderer.render(std::hint::black_box(&scene), CELL)));
            }
            let elapsed = started.elapsed() / runs;
            let (width, height) = board_pixel_size(CELL, scene.size);
            println!(
                "board image {name} {0}x{0} ({width}x{height} px): {1:.3} ms per image",
                scene.size,
                elapsed.as_secs_f64() * 1000.0
            );
            if !cfg!(debug_assertions) {
                assert!(elapsed.as_secs_f64() < 0.002, "board image {name} took {elapsed:?}");
            }
        }
        // 毎回すべて描いたとき（木目の盤から）の時間も参考に出す．
        let started = Instant::now();
        for _ in 0..20 {
            std::hint::black_box(render_board(&full_scene(), CELL));
        }
        println!(
            "board image from scratch: {:.3} ms per image",
            started.elapsed().as_secs_f64() * 1000.0 / 20.0
        );
    }
}
