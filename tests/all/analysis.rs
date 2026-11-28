//! 結果画面の «評価の推移の帯»（推定）と悪手の判定．
//!
//! 帯の値は CPU と同じ探索（`search::evaluate_moves`）を深さ固定・時間で打ち切らない設定（`estimate_limits()`）で
//! 呼んだ結果なので，テストでも同じ探索を手ごとに呼んで照らし合わせる．

use std::path::PathBuf;
use std::time::{Duration, Instant};

use rs_gomoku::analysis::{
    AHEAD_SCORE, BLUNDER_DROP, ESTIMATE_CANDIDATES, ESTIMATE_DEPTH, ESTIMATE_TIME_LIMIT, ESTIMATE_USE_VCF, PROVEN_SCORE, Standing, TrailPoint,
    blunder_counts, estimate_limits, evaluation_trail, flip, from_perspective, is_blunder, position_value, standing,
};
use rs_gomoku::game::{Game, Outcome, Rule, Side, cell_name};
use rs_gomoku::record::{Record, parse};
use rs_gomoku::search::{Evaluation, MATE_SCORE, SearchLimits, evaluate_moves, evaluate_moves_with_depth};

pub(crate) const RECORDS: [&str; 4] = ["black-wins-15.gmkrec", "overline-standard.gmkrec", "small-9.gmkrec", "unfinished.gmkrec"];

pub(crate) fn record(name: &str) -> Record {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("examples/records").join(name);
    parse(&std::fs::read_to_string(path).unwrap()).unwrap()
}

/// 五ができない塗り分け（`(列 + 2 × 行) mod 4 < 2` の交点を黒）で盤を埋め尽くす，引き分けの対局の着手．
/// 横は «黒黒白白» の繰り返し，縦は黒白の交互，斜めはどちらも 4 交点で一巡するので，どの向きにも 3 つ以上並ばない．
/// 中央に近い交点から黒・白の順に交互に置く．帯の切り詰めと計算時間（最も石の多い局面）を確かめるのに使う．
pub(crate) fn no_five_draw(size: usize) -> Vec<usize> {
    let middle = (size / 2) as isize;
    let ring = |cell: usize| {
        let (column, row) = ((cell % size) as isize, (cell / size) as isize);
        (column - middle).abs().max((row - middle).abs())
    };
    let (mut black, mut white): (Vec<usize>, Vec<usize>) = (0..size * size).partition(|&cell| (cell % size + 2 * (cell / size)) % 4 < 2);
    black.sort_by_key(|&cell| (ring(cell), cell));
    white.sort_by_key(|&cell| (ring(cell), cell));
    // 先手（黒）が 1 つ多いか同じ数になるように，外側の交点の色を入れ替える．
    while black.len() > white.len() + 1 {
        white.push(black.pop().unwrap());
    }
    while white.len() > black.len() {
        black.push(white.pop().unwrap());
    }
    let mut moves = Vec::with_capacity(size * size);
    let mut white = white.into_iter();
    for cell in black {
        moves.push(cell);
        if let Some(cell) = white.next() {
            moves.push(cell);
        }
    }
    moves
}

fn trail(record: &Record, perspective: Side) -> Vec<TrailPoint> {
    evaluation_trail(record.size, record.rule, record.first, &record.moves, perspective, estimate_limits())
}

/// 帯の値をテストの側で求め直す: 終局していれば実際の勝敗，そうでなければ探索の最善の手の評価を，表示する側の視点に直す．
fn expected_value(game: &Game, perspective: Side) -> Evaluation {
    let for_to_move = match game.outcome() {
        Some(Outcome::Win { side, .. }) => {
            assert_ne!(side, game.to_move, "the side that just moved is the winner");
            Evaluation::Loss(0)
        }
        Some(Outcome::Draw) => Evaluation::Score(0),
        None => evaluate_moves(game, estimate_limits())[0].1,
    };
    if game.to_move == perspective { for_to_move } else { flip(for_to_move) }
}

#[test]
fn the_estimate_uses_the_cpu_search_at_a_fixed_depth() {
    let limits = estimate_limits();
    assert_eq!(limits.max_depth, ESTIMATE_DEPTH);
    assert_eq!(limits.candidate_limit, ESTIMATE_CANDIDATES);
    assert_eq!(limits.use_vcf, ESTIMATE_USE_VCF);
    assert_eq!(limits.time_limit, ESTIMATE_TIME_LIMIT);
    assert_eq!(ESTIMATE_DEPTH % 2, 0, "an even depth keeps the value from swinging between the sides");
    // 期限は «開始時刻＋期限» が桁あふれしない長さ（桁あふれすると search は即座に打ち切る）．
    assert!(Instant::now().checked_add(ESTIMATE_TIME_LIMIT).is_some());
    assert_eq!(PROVEN_SCORE, MATE_SCORE - 1_000);
}

#[test]
fn the_search_is_never_cut_off_by_time() {
    // 全棋譜の全局面と，盤を埋め尽くす対局（最も石の多い局面）の一部で，反復深化が最後の深さまで終わっている．
    let mut positions = Vec::new();
    for name in RECORDS {
        let record = record(name);
        for ply in 0..=record.moves.len() {
            positions.push(record.game_at(ply).unwrap());
        }
    }
    for size in [15, 19] {
        let moves = no_five_draw(size);
        let mut game = Game::new(size, Rule::Freestyle, Side::Human);
        for (index, &cell) in moves.iter().enumerate() {
            game.play(cell).unwrap();
            if index % 40 == 20 {
                positions.push(game.clone());
            }
        }
    }
    for game in positions {
        if game.is_over() {
            continue;
        }
        let (evaluations, depth) = evaluate_moves_with_depth(&game, estimate_limits());
        assert_eq!(depth, ESTIMATE_DEPTH, "{} moves on {}x{}", game.history.len(), game.size, game.size);
        assert!(!evaluations.is_empty());
    }
    // 打ち切られると深さが足りなくなることも確かめておく（判定の仕組みそのものの確認）．
    let game = record("black-wins-15.gmkrec").game_at(6).unwrap();
    let rushed = SearchLimits {
        time_limit: Duration::ZERO,
        ..estimate_limits()
    };
    assert!(evaluate_moves_with_depth(&game, rushed).1 < ESTIMATE_DEPTH);
}

#[test]
fn trail_points_match_a_fixed_depth_search_per_move_from_both_sides() {
    for name in RECORDS {
        let record = record(name);
        for perspective in [Side::Human, Side::Cpu] {
            let points = trail(&record, perspective);
            assert_eq!(points.len(), record.moves.len(), "{name}");
            let mut game = Game::new(record.size, record.rule, record.first);
            for (index, (&cell, point)) in record.moves.iter().zip(&points).enumerate() {
                let mover = game.to_move;
                game.play(cell).unwrap();
                assert_eq!(point.mover, mover, "{name} move {}", index + 1);
                assert_eq!(point.cell, cell, "{name} move {}", index + 1);
                assert_eq!(
                    point.value,
                    expected_value(&game, perspective),
                    "{name} {perspective:?} move {}",
                    index + 1
                );
                assert_eq!(point.standing, standing(point.value), "{name} move {}", index + 1);
            }
        }
    }
}

#[test]
fn both_sides_see_mirrored_values() {
    for name in RECORDS {
        let record = record(name);
        let human = trail(&record, Side::Human);
        let cpu = trail(&record, Side::Cpu);
        for (h, c) in human.iter().zip(&cpu) {
            assert_eq!(h.value, flip(c.value), "{name}");
            assert_eq!(h.blunder, c.blunder, "the blunder does not depend on who is watching: {name}");
        }
    }
}

#[test]
fn a_finished_record_ends_on_the_real_result() {
    // black-wins-15: Alice（人間側・先手・黒）が 15 手目 i10 で縦に 5 つ並べて勝つ．
    let record = record("black-wins-15.gmkrec");
    let game = record.game_at(record.moves.len()).unwrap();
    assert!(matches!(game.outcome(), Some(Outcome::Win { side: Side::Human, .. })));
    assert_eq!(trail(&record, Side::Human).last().unwrap().value, Evaluation::Win(0));
    assert_eq!(trail(&record, Side::Cpu).last().unwrap().value, Evaluation::Loss(0));
    assert_eq!(trail(&record, Side::Human).last().unwrap().standing, Standing::Ahead);
    assert_eq!(trail(&record, Side::Cpu).last().unwrap().standing, Standing::Behind);

    // 盤を埋め尽くした引き分けで終わった局面は互角．
    let size = 7;
    let moves = no_five_draw(size);
    let mut game = Game::new(size, Rule::Freestyle, Side::Human);
    for &cell in &moves {
        game.play(cell).unwrap();
    }
    assert_eq!(game.outcome(), Some(Outcome::Draw));
    for perspective in [Side::Human, Side::Cpu] {
        let last = *evaluation_trail(size, Rule::Freestyle, Side::Human, &moves, perspective, estimate_limits())
            .last()
            .unwrap();
        assert_eq!(last.value, Evaluation::Score(0));
        assert_eq!(last.standing, Standing::Even);
    }
}

#[test]
fn an_overline_does_not_win_under_the_standard_rule() {
    // overline-standard: 11 手目 e5 で黒が a5〜f5 の 6 つを並べるが，標準ルールでは勝ちにならず対局は続く．
    let record = record("overline-standard.gmkrec");
    assert_eq!(record.rule, Rule::Standard);
    let after_overline = record.game_at(11).unwrap();
    assert_eq!(after_overline.outcome(), None);
    let points = trail(&record, Side::Human);
    assert_eq!(cell_name(points[10].cell, record.size), "e5");
    assert_ne!(points[10].value, Evaluation::Win(0), "six in a row is not a win under the standard rule");
    assert_eq!(points[10].standing, Standing::Behind);
    // 最後まで終局しないので，最後の点も実際の勝敗（Win(0)/Loss(0)）ではない．
    assert_eq!(record.game_at(record.moves.len()).unwrap().outcome(), None);
    assert!(!matches!(points.last().unwrap().value, Evaluation::Win(0) | Evaluation::Loss(0)));

    // 自由ルールなら同じ 6 つは勝ち（終局）で，最後の点は実際の勝敗になる．
    let freestyle = evaluation_trail(
        record.size,
        Rule::Freestyle,
        record.first,
        &record.moves[..11],
        Side::Human,
        estimate_limits(),
    );
    assert_eq!(freestyle.last().unwrap().value, Evaluation::Win(0));
}

/// 棋譜の名前，先手から見た段階，悪手の手（1 始まり），側ごとの悪手の数（人間側・CPU 側）．
type RecordCase = (&'static str, Vec<Standing>, Vec<usize>, (usize, usize));

#[test]
fn standings_and_blunders_of_every_record_are_fixed() {
    use Standing::{Ahead, Behind, Even};
    // 先手の側から見た段階と，悪手の手（1 始まり）．閾値を変えたらここが変わる（docs/development.md の根拠も直す）．
    let cases: [RecordCase; 4] = [
        (
            "black-wins-15.gmkrec",
            [vec![Even; 8], vec![Ahead; 7]].concat(),
            // 10 手目 Bob j7（i 列の黒の脅威を止めず，読み切りの負けに落ちた）．
            vec![10],
            (0, 1),
        ),
        (
            "overline-standard.gmkrec",
            vec![Even, Even, Even, Even, Even, Even, Even, Ahead, Behind, Even, Behind, Even, Behind],
            vec![8, 9, 10, 11, 12, 13],
            (3, 3),
        ),
        ("small-9.gmkrec", vec![Even, Even, Ahead, Behind, Behind], vec![], (0, 0)),
        ("unfinished.gmkrec", vec![Even, Even, Ahead, Ahead], vec![], (0, 0)),
    ];
    for (name, standings, blunders, (human, cpu)) in cases {
        let record = record(name);
        let points = trail(&record, record.first);
        assert_eq!(points.iter().map(|point| point.standing).collect::<Vec<_>>(), standings, "{name}");
        let actual = points
            .iter()
            .enumerate()
            .filter(|(_, point)| point.blunder)
            .map(|(index, _)| index + 1)
            .collect::<Vec<_>>();
        assert_eq!(actual, blunders, "{name}");
        let counts = blunder_counts(&points);
        assert_eq!((counts.human, counts.cpu), (human, cpu), "{name}");
    }
}

#[test]
fn values_of_the_black_wins_record_are_fixed() {
    // docs/development.md の根拠と同じ値．先手（Alice）の側から見た値．
    let record = record("black-wins-15.gmkrec");
    let values = trail(&record, Side::Human).iter().map(|point| point.value).collect::<Vec<_>>();
    let score = Evaluation::Score;
    assert_eq!(
        values,
        [
            score(13_700),
            score(1_880),
            score(14_260),
            score(3_600),
            score(12_520),
            score(5_000),
            score(-2_480),
            score(4_440),
            score(33_300),
            Evaluation::Win(5),
            score(9_999_996),
            Evaluation::Win(3),
            Evaluation::Win(2),
            Evaluation::Win(1),
            Evaluation::Win(0),
        ]
    );
}

#[test]
fn the_side_to_move_with_a_winning_point_is_ahead_and_the_other_side_behind() {
    // 15 路で先手（黒）が h8〜h11 に縦 4 つ，後手（白）は離れた所に 4 つ．先手の手番で h7 か h12 に置けば五．
    let size = 15;
    let cell = |column: usize, row: usize| row * size + column;
    let moves = [
        cell(7, 7),
        cell(0, 0),
        cell(7, 8),
        cell(2, 0),
        cell(7, 9),
        cell(4, 0),
        cell(7, 10),
        cell(14, 14),
    ];
    for first in [Side::Human, Side::Cpu] {
        let mut game = Game::new(size, Rule::Freestyle, first);
        for &move_ in &moves {
            game.play(move_).unwrap();
        }
        assert_eq!(game.to_move, first, "the first player (black, with the four) is to move");
        let value = position_value(&game, estimate_limits());
        assert_eq!(value, Evaluation::Win(1), "the side to move makes five with its next stone");
        assert_eq!(from_perspective(value, game.to_move, first), Evaluation::Win(1));
        assert_eq!(from_perspective(value, game.to_move, first.other()), Evaluation::Loss(1));

        let seen_by_first = evaluation_trail(size, Rule::Freestyle, first, &moves, first, estimate_limits());
        let seen_by_second = evaluation_trail(size, Rule::Freestyle, first, &moves, first.other(), estimate_limits());
        assert_eq!(seen_by_first.last().unwrap().standing, Standing::Ahead);
        assert_eq!(seen_by_second.last().unwrap().standing, Standing::Behind);
        // 7 手目の後は両端の開いた四（活四）で，白は止めきれない．8 手目（白）は既に負けの局面からの手なので悪手にしない．
        assert_eq!(seen_by_first[6].value, Evaluation::Win(2), "whatever white plays, black makes five next");
        assert_eq!(seen_by_first.last().unwrap().mover, first.other());
        assert!(!seen_by_first.last().unwrap().blunder);
    }
}

#[test]
fn a_finished_position_uses_the_outcome_not_the_search() {
    let record = record("black-wins-15.gmkrec");
    let game = record.game_at(record.moves.len()).unwrap();
    assert!(game.is_over());
    // 手番は CPU で，人間（黒）が勝っている．
    assert_eq!(game.to_move, Side::Cpu);
    assert_eq!(position_value(&game, estimate_limits()), Evaluation::Loss(0));
}

#[test]
fn handing_over_a_win_is_a_blunder_but_moving_in_a_lost_position_is_not() {
    let (win, loss, score) = (Evaluation::Win, Evaluation::Loss, Evaluation::Score);
    // 勝ちの局面から負けを渡す．
    assert!(is_blunder(win(1), loss(2)));
    assert!(is_blunder(score(PROVEN_SCORE), loss(3)));
    // 勝ちから互角への転落．
    assert!(is_blunder(win(3), score(0)));
    assert!(is_blunder(win(3), score(AHEAD_SCORE - 1)));
    // 勝ちを逃しても優勢は保った．
    assert!(!is_blunder(win(3), score(AHEAD_SCORE)));
    assert!(!is_blunder(win(3), win(2)));
    assert!(!is_blunder(win(5), score(MATE_SCORE - 4)));
    // 既に負けの局面から指す手は悪手にしない（点数で返った読み切りの負けも同じ）．
    assert!(!is_blunder(loss(2), loss(1)));
    assert!(!is_blunder(loss(4), score(-500)));
    assert!(!is_blunder(score(-(MATE_SCORE - 3)), loss(2)));
    // 読み切りの負けに落ちた．
    assert!(is_blunder(score(40), loss(3)));
    assert!(is_blunder(score(-30_000), loss(3)));
    assert!(is_blunder(score(10_000), score(-(MATE_SCORE - 2))));
    assert!(!is_blunder(score(-30_000), win(5)));
    // 読み切りでない点数は下がり幅で判定する．
    assert!(is_blunder(score(50), score(50 - BLUNDER_DROP)));
    assert!(!is_blunder(score(50), score(50 - BLUNDER_DROP + 1)));
    assert!(!is_blunder(score(-50), score(30_000)));

    // 実際の対局: 勝ちを渡す手と，読み切りの負けの局面からの手．
    let record = record("black-wins-15.gmkrec");
    let points = trail(&record, Side::Human);
    // 10 手目 Bob j7 は悪手．11 手目以降の Bob の手は既に負けの局面からの手なので悪手にしない．
    assert!(points[9].blunder);
    assert_eq!(points[9].mover, Side::Cpu);
    for point in &points[10..] {
        assert!(!point.blunder, "{point:?}");
    }
}

#[test]
fn standing_uses_the_ahead_threshold_symmetrically() {
    assert_eq!(standing(Evaluation::Score(AHEAD_SCORE)), Standing::Ahead);
    assert_eq!(standing(Evaluation::Score(AHEAD_SCORE - 1)), Standing::Even);
    assert_eq!(standing(Evaluation::Score(0)), Standing::Even);
    assert_eq!(standing(Evaluation::Score(-AHEAD_SCORE + 1)), Standing::Even);
    assert_eq!(standing(Evaluation::Score(-AHEAD_SCORE)), Standing::Behind);
    assert_eq!(standing(Evaluation::Win(9)), Standing::Ahead);
    assert_eq!(standing(Evaluation::Loss(9)), Standing::Behind);
}

#[test]
fn the_no_five_filling_never_makes_five_and_fills_the_board() {
    for size in [7, 9, 15, 19] {
        let moves = no_five_draw(size);
        assert_eq!(moves.len(), size * size);
        let mut game = Game::new(size, Rule::Freestyle, Side::Human);
        for (index, &cell) in moves.iter().enumerate() {
            assert_eq!(game.outcome(), None, "{size}: move {index}");
            game.play(cell).unwrap();
        }
        assert_eq!(game.outcome(), Some(Outcome::Draw), "{size}");
    }
}

/// 深さ・閾値を選んだときの値（各棋譜の評価の列）を書き出す．`--ignored --nocapture` で見る．
#[test]
#[ignore = "prints the evaluation table used to choose the thresholds"]
fn print_evaluation_table() {
    println!(
        "ESTIMATE_DEPTH = {ESTIMATE_DEPTH}, ESTIMATE_CANDIDATES = {ESTIMATE_CANDIDATES}, ESTIMATE_USE_VCF = {ESTIMATE_USE_VCF}, \
         AHEAD_SCORE = {AHEAD_SCORE}, BLUNDER_DROP = {BLUNDER_DROP}"
    );
    for name in RECORDS {
        let record = record(name);
        println!(
            "{name} (rule = {:?}, first = {:?}, seen from the first player)",
            record.rule, record.first
        );
        let mut game = Game::new(record.size, record.rule, record.first);
        let mut before = position_value(&game, estimate_limits());
        println!("   0 start value (black to move) {before:?}");
        for (index, (&cell, point)) in record.moves.iter().zip(trail(&record, record.first)).enumerate() {
            let mover = game.to_move;
            let stone = game.stone_for(mover);
            game.play(cell).unwrap();
            let after = flip(position_value(&game, estimate_limits()));
            let drop = match (before, after) {
                (Evaluation::Score(b), Evaluation::Score(a)) => format!("{}", b - a),
                _ => "-".into(),
            };
            println!(
                "  {:>2} {mover:?}({stone:?}) {:<3} value {:?} {:?} | mover before {before:?} after {after:?} drop {drop}{}",
                index + 1,
                cell_name(cell, record.size),
                point.value,
                point.standing,
                if point.blunder { "  BLUNDER" } else { "" }
            );
            before = flip(after);
        }
    }
}

/// 帯の計算時間（release で測る）: 15×15 の盤を埋め尽くす 225 手と，19×19 の 361 手．1 手あたりの最大も出す．
#[test]
#[ignore = "prints the time to estimate the band of the longest games"]
fn print_trail_time() {
    for size in [15, 19] {
        let moves = no_five_draw(size);
        let mut game = Game::new(size, Rule::Freestyle, Side::Human);
        let mut worst = Duration::ZERO;
        for &cell in &moves {
            game.play(cell).unwrap();
            let started = Instant::now();
            let _ = position_value(&game, estimate_limits());
            worst = worst.max(started.elapsed());
        }
        let started = Instant::now();
        let points = evaluation_trail(size, Rule::Freestyle, Side::Human, &moves, Side::Human, estimate_limits());
        println!(
            "{size}x{size}: {} moves, trail {:?}, worst per move {worst:?}",
            points.len(),
            started.elapsed()
        );
    }
    for name in RECORDS {
        let record = record(name);
        let started = Instant::now();
        let points = trail(&record, record.first);
        println!("{name}: {} moves, trail {:?}", points.len(), started.elapsed());
    }
}
