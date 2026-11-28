//! 結果画面の «評価の推移の帯» の推定と悪手の判定．UI に依存しない．
//!
//! 五目並べは読み切れないので，帯の値は **推定** である．各手を指した後の局面を，CPU と同じ探索
//! [`search::evaluate_moves`] で深さ [`ESTIMATE_DEPTH`]・候補数 [`ESTIMATE_CANDIDATES`]・VCF なしに固定し，
//! 時間では打ち切らない（[`ESTIMATE_TIME_LIMIT`] は十分に長い．同じ局面にはいつも同じ値が出る）．
//! 局面の値は «手番側の最善の手の評価»（`evaluate_moves` の先頭）で，それを表示する側（`perspective`）の視点に直して並べる．
//!
//! - 探索が勝ち・負けを読み切ったとき（[`Evaluation::Win`]・[`Evaluation::Loss`]）はその値を使う．
//!   `negamax` が読み切った勝ち・負けは `±(MATE_SCORE − 手数)` の [`Evaluation::Score`] で返るので，
//!   [`PROVEN_SCORE`] 以上の大きさの点数も読み切りとして扱う（段階と悪手の判定で）．
//! - 終局した局面は探索せず，実際の勝敗（[`Game::outcome`]）から値を決める（勝った側の `Win(0)`，引き分けは `Score(0)`）．
//!   標準ルールの長連（6 つ以上）は `outcome` が勝ちにしないので，終局にならない．
//! - 3 段階（優勢・互角・劣勢）は [`AHEAD_SCORE`] で分ける．
//! - 悪手は «指した側から見た評価が [`BLUNDER_DROP`] 以上下がった手»．読み切った勝ちから互角以下・負けへの転落も悪手．
//!   指す前に既に読み切りの負けだった手は悪手にしない．
//!
//! 深さと閾値を選んだ根拠（`examples/records/` の全棋譜の評価の列と計算時間）は `docs/development.md` と
//! テスト（`tests/all/analysis.rs`）にある．

use std::time::Duration;

use crate::game::{Game, Outcome, Rule, Side};
use crate::search::{Evaluation, MATE_SCORE, SearchLimits, evaluate_moves};

/// 推定に使う探索の深さ（手）．
pub const ESTIMATE_DEPTH: u8 = 2;
/// 推定に使う候補手の数．
pub const ESTIMATE_CANDIDATES: usize = 12;
/// 推定でも VCF（四の連続で勝ち切る手）を探す．読み切りの勝ち・負けが早く出る．
pub const ESTIMATE_USE_VCF: bool = true;
/// 推定の探索の期限．時間で打ち切らないための十分に長い値（打ち切りが起きないことはテストで確かめる）．
pub const ESTIMATE_TIME_LIMIT: Duration = Duration::from_secs(3_600);
/// 優勢・劣勢とみなす点数の絶対値の下限．これより小さい点数は互角．
pub const AHEAD_SCORE: i32 = 20_000;
/// 悪手とみなす，指した側から見た点数の下がり幅の下限．
pub const BLUNDER_DROP: i32 = 50_000;
/// この大きさ以上の点数は，探索が読み切った勝ち（負け）を表す．
pub const PROVEN_SCORE: i32 = MATE_SCORE - 1_000;

/// 推定に使う探索の設定．
pub const fn estimate_limits() -> SearchLimits {
    SearchLimits {
        max_depth: ESTIMATE_DEPTH,
        candidate_limit: ESTIMATE_CANDIDATES,
        time_limit: ESTIMATE_TIME_LIMIT,
        use_vcf: ESTIMATE_USE_VCF,
    }
}

/// 表示する側から見た局面の段階．
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Standing {
    Ahead,
    Even,
    Behind,
}

/// 帯の 1 区画（1 手）．
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct TrailPoint {
    /// この手を指した側．
    pub mover: Side,
    /// 置いた交点．
    pub cell: usize,
    /// この手を指した後の局面の，`perspective` の側から見た値．
    pub value: Evaluation,
    /// `value` の段階．
    pub standing: Standing,
    /// 悪手か（[`is_blunder`]）．
    pub blunder: bool,
}

/// 値を相手の側から見た値に直す（negamax の符号の反転）．
pub fn flip(value: Evaluation) -> Evaluation {
    match value {
        Evaluation::Win(turns) => Evaluation::Loss(turns),
        Evaluation::Loss(turns) => Evaluation::Win(turns),
        Evaluation::Score(score) => Evaluation::Score(-score),
    }
}

/// 手番側から見た値 `value` を，`perspective` の側から見た値に直す．
pub fn from_perspective(value: Evaluation, to_move: Side, perspective: Side) -> Evaluation {
    if to_move == perspective { value } else { flip(value) }
}

/// 局面の値（手番側から見た値）．終局していれば実際の勝敗，そうでなければ探索の最善の手の評価．
pub fn position_value(game: &Game, limits: SearchLimits) -> Evaluation {
    match game.outcome() {
        Some(Outcome::Win { side, .. }) => {
            if side == game.to_move {
                Evaluation::Win(0)
            } else {
                Evaluation::Loss(0)
            }
        }
        Some(Outcome::Draw) => Evaluation::Score(0),
        None => evaluate_moves(game, limits)
            .first()
            .map_or(Evaluation::Score(0), |&(_, evaluation)| evaluation),
    }
}

/// 読み切った勝ち（`Some(true)`）・負け（`Some(false)`）か．点数で返った読み切り（[`PROVEN_SCORE`] 以上）も含む．
pub fn proven(value: Evaluation) -> Option<bool> {
    match value {
        Evaluation::Win(_) => Some(true),
        Evaluation::Loss(_) => Some(false),
        Evaluation::Score(score) if score >= PROVEN_SCORE => Some(true),
        Evaluation::Score(score) if score <= -PROVEN_SCORE => Some(false),
        Evaluation::Score(_) => None,
    }
}

/// 値の段階．
pub fn standing(value: Evaluation) -> Standing {
    match value {
        Evaluation::Win(_) => Standing::Ahead,
        Evaluation::Loss(_) => Standing::Behind,
        Evaluation::Score(score) if score >= AHEAD_SCORE => Standing::Ahead,
        Evaluation::Score(score) if score <= -AHEAD_SCORE => Standing::Behind,
        Evaluation::Score(_) => Standing::Even,
    }
}

/// 悪手か．`before` は指す前の局面の，`after` は指した後の局面の値で，どちらも **指した側** から見た値．
///
/// - 指す前が読み切りの負けなら悪手にしない（もう取り返せない）．
/// - 指す前が読み切りの勝ちなら，指した後に優勢を保てない（互角以下・負け）とき悪手．
/// - 指した後が読み切りの負けなら悪手（指す前は負けと決まっていなかった）．
/// - どちらも読み切りでない点数なら，[`BLUNDER_DROP`] 以上下がったとき悪手．
pub fn is_blunder(before: Evaluation, after: Evaluation) -> bool {
    match (proven(before), proven(after)) {
        (Some(false), _) => false,
        (Some(true), _) => standing(after) != Standing::Ahead,
        (None, Some(false)) => true,
        (None, Some(true)) => false,
        (None, None) => before.score() - after.score() >= BLUNDER_DROP,
    }
}

/// 盤の大きさ `size`・ルール `rule`・先手 `first` から始めて，`moves` の各手を指した後の局面を，
/// `perspective` の側から見た値で並べる．合法でない手に出会ったら，そこまでの点を返す．
pub fn evaluation_trail(size: usize, rule: Rule, first: Side, moves: &[usize], perspective: Side, limits: SearchLimits) -> Vec<TrailPoint> {
    let Ok(mut game) = Game::try_new(size, rule, first) else {
        return Vec::new();
    };
    let mut points = Vec::with_capacity(moves.len());
    // 指す前の局面の値（手番側＝指す側から見た値）．
    let mut before = position_value(&game, limits);
    for &cell in moves {
        let mover = game.to_move;
        if game.play(cell).is_err() {
            break;
        }
        let after_to_move = position_value(&game, limits);
        // 指した後は相手の手番なので，指した側から見た値は符号を反転したもの．
        let after_mover = flip(after_to_move);
        let value = from_perspective(after_to_move, game.to_move, perspective);
        points.push(TrailPoint {
            mover,
            cell,
            value,
            standing: standing(value),
            blunder: is_blunder(before, after_mover),
        });
        before = after_to_move;
    }
    points
}

/// 側ごとの悪手の数．
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct BlunderCounts {
    pub human: usize,
    pub cpu: usize,
}

impl BlunderCounts {
    pub fn of(&self, side: Side) -> usize {
        match side {
            Side::Human => self.human,
            Side::Cpu => self.cpu,
        }
    }
}

/// 悪手の数（側ごと）．
pub fn blunder_counts(points: &[TrailPoint]) -> BlunderCounts {
    points
        .iter()
        .filter(|point| point.blunder)
        .fold(BlunderCounts::default(), |mut counts, point| {
            match point.mover {
                Side::Human => counts.human += 1,
                Side::Cpu => counts.cpu += 1,
            }
            counts
        })
}
