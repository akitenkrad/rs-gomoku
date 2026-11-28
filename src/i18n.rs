//! 画面とテキスト出力に用いる日本語・英語の文言．

use std::fmt::Display;

use crate::graphics::GraphicsReason;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Lang {
    #[default]
    En,
    Ja,
}

impl Lang {
    pub fn toggle(self) -> Self {
        match self {
            Self::En => Self::Ja,
            Self::Ja => Self::En,
        }
    }

    #[allow(clippy::should_implement_trait)]
    pub fn from_str(value: &str) -> Option<Self> {
        if value.eq_ignore_ascii_case("en") {
            Some(Self::En)
        } else if value.eq_ignore_ascii_case("ja") {
            Some(Self::Ja)
        } else {
            None
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::En => "English",
            Self::Ja => "日本語",
        }
    }

    pub fn default_human_name(self) -> &'static str {
        match self {
            Self::En => "You",
            Self::Ja => "あなた",
        }
    }

    pub fn default_cpu_name(self) -> &'static str {
        "CPU"
    }

    pub fn placed(self, name: &str, cell: &str) -> String {
        match self {
            Self::En => format!("{name} placed at {cell}"),
            Self::Ja => format!("{name} が {cell} に打ちました"),
        }
    }

    pub fn showing_move(self, position: usize) -> String {
        match self {
            Self::En => format!("Showing move {position}"),
            Self::Ja => format!("{position} 手目を表示しています"),
        }
    }

    pub fn replay_position(self, position: usize) -> String {
        self.showing_move(position)
    }

    pub fn cpu_selected(self, cell: &str) -> String {
        match self {
            Self::En => format!("CPU selected {cell}"),
            Self::Ja => format!("CPU は {cell} を選びました"),
        }
    }

    pub fn winner(self, name: &str) -> String {
        match self {
            Self::En => format!("{name} wins"),
            Self::Ja => format!("{name} の勝ち"),
        }
    }

    pub fn record_saved(self, path: &str) -> String {
        match self {
            Self::En => format!("Record saved: {path}"),
            Self::Ja => format!("棋譜を保存しました: {path}"),
        }
    }

    pub fn record_save_failed(self, error: impl Display) -> String {
        match self {
            Self::En => format!("Failed to save record: {error}"),
            Self::Ja => format!("棋譜の保存に失敗しました: {error}"),
        }
    }

    pub fn resize(self, min_width: u16, min_height: u16, width: u16, height: u16) -> String {
        match self {
            Self::En => format!("Resize the terminal to at least {min_width}x{min_height} (currently {width}x{height})"),
            Self::Ja => format!("端末を {min_width}x{min_height} 以上に広げてください (現在 {width}x{height})"),
        }
    }

    pub fn replay_progress(self, position: usize, total: usize) -> String {
        match self {
            Self::En => format!("Move {position}/{total}"),
            Self::Ja => format!("手数 {position}/{total}"),
        }
    }

    pub fn turn(self, name: &str, stone: &str) -> String {
        match self {
            Self::En if name == self.default_human_name() => format!("Your turn — {stone}"),
            Self::En => format!("{name}'s turn — {stone}"),
            Self::Ja => format!("{name}の手番 — {stone}"),
        }
    }

    pub fn stats(self, wins: u32, losses: u32, draws: u32) -> String {
        match self {
            Self::En => format!("  Wins {wins}   Losses {losses}   Draws {draws}"),
            Self::Ja => format!("  勝 {wins}   敗 {losses}   分 {draws}"),
        }
    }

    pub fn evaluation(self, result: Msg, turns: u16) -> String {
        format!("{} {turns}", result.text(self))
    }

    /// 結果のカードの 1 行（«項目 値»）．
    pub fn card_item(self, label: &str, value: &str) -> String {
        format!("{label} {value}")
    }

    /// 結果のカードのセッション戦績（短い形）．
    pub fn compact_stats(self, wins: u32, losses: u32, draws: u32) -> String {
        match self {
            Self::En => format!("W{wins} L{losses} D{draws}"),
            Self::Ja => format!("{wins}勝 {losses}敗 {draws}分"),
        }
    }

    /// 結果のカードのヒントを使った回数．
    pub fn hints_used(self, count: u32) -> String {
        match self {
            Self::En => format!("{} {count}", Msg::HintsUsed.text(self)),
            Self::Ja => format!("{} {count} 回", Msg::HintsUsed.text(self)),
        }
    }

    pub fn moves_count(self, count: usize) -> String {
        match self {
            Self::En => format!("Moves {count}"),
            Self::Ja => format!("手数 {count}"),
        }
    }

    pub fn move_line(self, index: usize, name: &str, stone: &str, cell: &str) -> String {
        match self {
            Self::En => format!("Move {index}: {name} {stone} {cell}"),
            Self::Ja => format!("手数 {index}: {name} {stone} {cell}"),
        }
    }

    pub fn result_winner(self, name: &str) -> String {
        match self {
            Self::En => format!("Result: {name} wins"),
            Self::Ja => format!("結果: {name} の勝ち"),
        }
    }

    pub fn board_rule(self, size: usize, rule: &str) -> String {
        match self {
            Self::En => format!("{size}x{size}  {rule}"),
            Self::Ja => format!("{size}路  {rule}ルール"),
        }
    }

    pub fn board_size(self, size: usize) -> String {
        match self {
            Self::En => format!("{size}x{size}"),
            Self::Ja => format!("{size} 路"),
        }
    }

    pub fn first_player(self, name: &str, stone: &str) -> String {
        match self {
            Self::En => format!("{name} ({stone})"),
            Self::Ja => format!("{name}（{stone}）"),
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Msg {
    TitleSubtitle,
    StartGame,
    Difficulty,
    First,
    Rule,
    BoardSize,
    Language,
    Quit,
    Settings,
    StartPrompt,
    Easy,
    Normal,
    Strong,
    Freestyle,
    Standard,
    Black,
    White,
    HumanTurn,
    CpuThinking,
    CpuSelected,
    CellUnavailable,
    HumanWins,
    CpuWins,
    Draw,
    RecordStart,
    EndOfRecord,
    RecordFinished,
    Paused,
    Playing,
    Finished,
    Speed,
    Turn,
    Board,
    EvalWin,
    EvalLoss,
    Calculating,
    TopMoves,
    Hint,
    HighlightWinning,
    CannotAvoidLoss,
    Status,
    SessionScore,
    MoveLog,
    PlayPause,
    PreviousNext,
    BeginningEnd,
    Evaluation,
    NewGame,
    Save,
    Title,
    Select,
    ArrowKeys,
    Place,
    New,
    Back,
    End,
    Result,
    ResultDraw,
    ResultUnfinished,
    About,
    AboutDescription,
    AboutRules,
    AboutRulePlace,
    AboutRuleWin,
    AboutRuleOverline,
    AboutEvaluation,
    AboutEvalPanel,
    AboutEvalProved,
    AboutEvalScore,
    AboutDifficulty,
    AboutEasy,
    AboutNormal,
    AboutStrong,
    AboutControls,
    AboutControlPlay,
    AboutControlGame,
    AboutControlTitle,
    AboutVersion,
    AboutRepository,
    AboutBack,
    GraphicsDisabled,
    GraphicsNotTerminal,
    GraphicsMultiplexerAuto,
    GraphicsDetected,
    GraphicsExplicit,
    GraphicsExplicitWindowSize,
    GraphicsNoImageProtocol,
    GraphicsQueryUnavailable,
    GraphicsMissingCellSize,
    GraphicsModeLabel,
    GraphicsCellPixelsLabel,
    GraphicsReasonLabel,
    Yes,
    No,
    GraphicsDemoHint,
    GraphicsUnavailable,
    BackOne,
    Beginning,
    Analyzing,
    Estimate,
    Ahead,
    Even,
    Behind,
    Blunder,
    Blunders,
    HintsUsed,
}

impl Msg {
    pub const ALL: [Self; 106] = [
        Self::TitleSubtitle,
        Self::StartGame,
        Self::Difficulty,
        Self::First,
        Self::Rule,
        Self::BoardSize,
        Self::Language,
        Self::Quit,
        Self::Settings,
        Self::StartPrompt,
        Self::Easy,
        Self::Normal,
        Self::Strong,
        Self::Freestyle,
        Self::Standard,
        Self::Black,
        Self::White,
        Self::HumanTurn,
        Self::CpuThinking,
        Self::CpuSelected,
        Self::CellUnavailable,
        Self::HumanWins,
        Self::CpuWins,
        Self::Draw,
        Self::RecordStart,
        Self::EndOfRecord,
        Self::RecordFinished,
        Self::Paused,
        Self::Playing,
        Self::Finished,
        Self::Speed,
        Self::Turn,
        Self::Board,
        Self::EvalWin,
        Self::EvalLoss,
        Self::Calculating,
        Self::TopMoves,
        Self::Hint,
        Self::HighlightWinning,
        Self::CannotAvoidLoss,
        Self::Status,
        Self::SessionScore,
        Self::MoveLog,
        Self::PlayPause,
        Self::PreviousNext,
        Self::BeginningEnd,
        Self::Evaluation,
        Self::NewGame,
        Self::Save,
        Self::Title,
        Self::Select,
        Self::ArrowKeys,
        Self::Place,
        Self::New,
        Self::Back,
        Self::End,
        Self::Result,
        Self::ResultDraw,
        Self::ResultUnfinished,
        Self::About,
        Self::AboutDescription,
        Self::AboutRules,
        Self::AboutRulePlace,
        Self::AboutRuleWin,
        Self::AboutRuleOverline,
        Self::AboutEvaluation,
        Self::AboutEvalPanel,
        Self::AboutEvalProved,
        Self::AboutEvalScore,
        Self::AboutDifficulty,
        Self::AboutEasy,
        Self::AboutNormal,
        Self::AboutStrong,
        Self::AboutControls,
        Self::AboutControlPlay,
        Self::AboutControlGame,
        Self::AboutControlTitle,
        Self::AboutVersion,
        Self::AboutRepository,
        Self::AboutBack,
        Self::GraphicsDisabled,
        Self::GraphicsNotTerminal,
        Self::GraphicsMultiplexerAuto,
        Self::GraphicsDetected,
        Self::GraphicsExplicit,
        Self::GraphicsExplicitWindowSize,
        Self::GraphicsNoImageProtocol,
        Self::GraphicsQueryUnavailable,
        Self::GraphicsMissingCellSize,
        Self::GraphicsModeLabel,
        Self::GraphicsCellPixelsLabel,
        Self::GraphicsReasonLabel,
        Self::Yes,
        Self::No,
        Self::GraphicsDemoHint,
        Self::GraphicsUnavailable,
        Self::BackOne,
        Self::Beginning,
        Self::Analyzing,
        Self::Estimate,
        Self::Ahead,
        Self::Even,
        Self::Behind,
        Self::Blunder,
        Self::Blunders,
        Self::HintsUsed,
    ];

    pub fn text(self, lang: Lang) -> &'static str {
        match (self, lang) {
            (Self::TitleSubtitle, Lang::En) => "Gomoku in your terminal — play, analyse, replay",
            (Self::TitleSubtitle, Lang::Ja) => "ターミナル五目並べ — 対局・解析・棋譜再生",
            (Self::StartGame, Lang::En) => "Start game",
            (Self::StartGame, Lang::Ja) => "対局開始",
            (Self::Difficulty, Lang::En) => "Difficulty",
            (Self::Difficulty, Lang::Ja) => "難易度",
            (Self::First, Lang::En) => "First player",
            (Self::First, Lang::Ja) => "先手",
            (Self::Rule, Lang::En) => "Rule",
            (Self::Rule, Lang::Ja) => "ルール",
            (Self::BoardSize, Lang::En) => "Board size",
            (Self::BoardSize, Lang::Ja) => "盤サイズ",
            (Self::Language, Lang::En) => "Language",
            (Self::Language, Lang::Ja) => "言語",
            (Self::Quit, Lang::En) => "Quit",
            (Self::Quit, Lang::Ja) => "終了",
            (Self::Settings, Lang::En) => "Settings",
            (Self::Settings, Lang::Ja) => "設定",
            (Self::StartPrompt, Lang::En) => "Press Enter / Space to start",
            (Self::StartPrompt, Lang::Ja) => "Enter / Space で開始",
            (Self::Easy, Lang::En) => "Easy",
            (Self::Easy, Lang::Ja) => "やさしい",
            (Self::Normal, Lang::En) => "Normal",
            (Self::Normal, Lang::Ja) => "ふつう",
            (Self::Strong, Lang::En) => "Strong",
            (Self::Strong, Lang::Ja) => "つよい",
            (Self::Freestyle, Lang::En) => "Freestyle",
            (Self::Freestyle, Lang::Ja) => "自由",
            (Self::Standard, Lang::En) => "Standard",
            (Self::Standard, Lang::Ja) => "標準",
            (Self::Black, Lang::En) => "Black",
            (Self::Black, Lang::Ja) => "黒",
            (Self::White, Lang::En) => "White",
            (Self::White, Lang::Ja) => "白",
            (Self::HumanTurn, Lang::En) => "Your turn — choose an intersection, then Enter",
            (Self::HumanTurn, Lang::Ja) => "あなたの番です．交点を選んで Enter",
            (Self::CpuThinking, Lang::En) => "CPU is thinking",
            (Self::CpuThinking, Lang::Ja) => "CPU が考えています",
            (Self::CpuSelected, Lang::En) => "CPU selected a move",
            (Self::CpuSelected, Lang::Ja) => "CPU が着手を選びました",
            (Self::CellUnavailable, Lang::En) => "You cannot place there",
            (Self::CellUnavailable, Lang::Ja) => "その交点には打てません",
            (Self::HumanWins, Lang::En) => "You win!",
            (Self::HumanWins, Lang::Ja) => "あなたの勝ちです！",
            (Self::CpuWins, Lang::En) => "CPU wins",
            (Self::CpuWins, Lang::Ja) => "CPU の勝ちです",
            (Self::Draw, Lang::En) => "Draw",
            (Self::Draw, Lang::Ja) => "引き分けです",
            (Self::RecordStart, Lang::En) => "Start of record",
            (Self::RecordStart, Lang::Ja) => "棋譜の先頭です",
            (Self::EndOfRecord, Lang::En) => "End of record",
            (Self::EndOfRecord, Lang::Ja) => "棋譜の終わりです",
            (Self::RecordFinished, Lang::En) => "Record is already finished",
            (Self::RecordFinished, Lang::Ja) => "終局後には着手できません",
            (Self::Paused, Lang::En) => "Paused",
            (Self::Paused, Lang::Ja) => "一時停止",
            (Self::Playing, Lang::En) => "Playing",
            (Self::Playing, Lang::Ja) => "再生中",
            (Self::Finished, Lang::En) => "Finished",
            (Self::Finished, Lang::Ja) => "再生終了",
            (Self::Speed, Lang::En) => "Speed",
            (Self::Speed, Lang::Ja) => "速度",
            (Self::Turn, Lang::En) => "Turn",
            (Self::Turn, Lang::Ja) => "手番",
            (Self::Board, Lang::En) => "Board",
            (Self::Board, Lang::Ja) => "盤面",
            (Self::EvalWin, Lang::En) => "Win",
            (Self::EvalWin, Lang::Ja) => "勝",
            (Self::EvalLoss, Lang::En) => "Loss",
            (Self::EvalLoss, Lang::Ja) => "負",
            (Self::Calculating, Lang::En) => "… calculating",
            (Self::Calculating, Lang::Ja) => "… 計算中",
            (Self::TopMoves, Lang::En) => "Top 5 moves",
            (Self::TopMoves, Lang::Ja) => "上位 5 手",
            (Self::Hint, Lang::En) => "Hint",
            (Self::Hint, Lang::Ja) => "ヒント",
            (Self::HighlightWinning, Lang::En) => "Highlighting winning moves",
            (Self::HighlightWinning, Lang::Ja) => "勝てる手を強調中",
            (Self::CannotAvoidLoss, Lang::En) => "A loss cannot be avoided",
            (Self::CannotAvoidLoss, Lang::Ja) => "負けを避けられません",
            (Self::Status, Lang::En) => "Status",
            (Self::Status, Lang::Ja) => "状態",
            (Self::SessionScore, Lang::En) => "Session score",
            (Self::SessionScore, Lang::Ja) => "セッション戦績",
            (Self::MoveLog, Lang::En) => "Move log",
            (Self::MoveLog, Lang::Ja) => "着手ログ",
            (Self::PlayPause, Lang::En) => "Play/Pause",
            (Self::PlayPause, Lang::Ja) => "再生/停止",
            (Self::PreviousNext, Lang::En) => "Previous/Next",
            (Self::PreviousNext, Lang::Ja) => "前後",
            (Self::BeginningEnd, Lang::En) => "Beginning/End",
            (Self::BeginningEnd, Lang::Ja) => "先頭/末尾",
            (Self::Evaluation, Lang::En) => "Evaluation",
            (Self::Evaluation, Lang::Ja) => "評価",
            (Self::NewGame, Lang::En) => "New game",
            (Self::NewGame, Lang::Ja) => "新しい対局",
            (Self::Save, Lang::En) => "Save",
            (Self::Save, Lang::Ja) => "保存",
            (Self::Title, Lang::En) => "Title",
            (Self::Title, Lang::Ja) => "タイトル",
            (Self::Select, Lang::En) => "Select",
            (Self::Select, Lang::Ja) => "選択",
            (Self::ArrowKeys, Lang::En) => "Arrows",
            (Self::ArrowKeys, Lang::Ja) => "矢印",
            (Self::Place, Lang::En) => "Place",
            (Self::Place, Lang::Ja) => "置く",
            (Self::New, Lang::En) => "New",
            (Self::New, Lang::Ja) => "新規",
            (Self::Back, Lang::En) => "Back",
            (Self::Back, Lang::Ja) => "戻る",
            (Self::End, Lang::En) => "End",
            (Self::End, Lang::Ja) => "終了",
            (Self::Result, Lang::En) => "Result",
            (Self::Result, Lang::Ja) => "結果",
            (Self::ResultDraw, Lang::En) => "Result: draw",
            (Self::ResultDraw, Lang::Ja) => "結果: 引き分け",
            (Self::ResultUnfinished, Lang::En) => "Result: unfinished",
            (Self::ResultUnfinished, Lang::Ja) => "結果: 未終局",
            (Self::About, Lang::En) => "About",
            (Self::About, Lang::Ja) => "このゲームについて",
            (Self::AboutDescription, Lang::En) => "Gomoku in your terminal: play the CPU, read its evaluations, replay records.",
            (Self::AboutDescription, Lang::Ja) => "ターミナルで遊ぶ五目並べ．CPU と対局し，評価を読み，棋譜を再生できます．",
            (Self::AboutRules, Lang::En) => "Rules",
            (Self::AboutRules, Lang::Ja) => "ルール",
            (Self::AboutRulePlace, Lang::En) => "Black moves first. Players take turns placing a stone on an empty point.",
            (Self::AboutRulePlace, Lang::Ja) => "先手は黒．空いている交点に，交互に石を 1 つずつ置きます．",
            (Self::AboutRuleWin, Lang::En) => "Five in a row across, down or diagonally wins. A full board is a draw.",
            (Self::AboutRuleWin, Lang::Ja) => "縦・横・斜めに 5 つ並べた方が勝ち．盤が埋まれば引き分けです．",
            (Self::AboutRuleOverline, Lang::En) => "Freestyle: 6 or more wins too. Standard: exactly 5 only. No forbidden moves.",
            (Self::AboutRuleOverline, Lang::Ja) => "自由: 6 つ以上でも勝ち．標準: ちょうど 5 つだけ．禁じ手はありません．",
            (Self::AboutEvaluation, Lang::En) => "Evaluation (e) and hint (h): values for the player to move",
            (Self::AboutEvaluation, Lang::Ja) => "評価 (e) とヒント (h): 手番側から見た値",
            (Self::AboutEvalPanel, Lang::En) => "Top 5 moves ranks the candidates (◆ on the board); h puts ◇ on the best one.",
            (Self::AboutEvalPanel, Lang::Ja) => "上位 5 手に候補を良い順に表示 (盤では ◆)．h で最善の交点に ◇ が付きます．",
            (Self::AboutEvalProved, Lang::En) => "Win n / Loss n: proved result; the game ends in n moves, counting this one.",
            (Self::AboutEvalProved, Lang::Ja) => "勝 n / 負 n: 読み切った結果．この手を含めて n 手で終局します．",
            (Self::AboutEvalScore, Lang::En) => "+n / -n: a heuristic score (higher is better).  … calculating: searching.",
            (Self::AboutEvalScore, Lang::Ja) => "+n / -n: 読み切れないときの目安 (大きいほど有利)．… 計算中: 探索中．",
            (Self::AboutDifficulty, Lang::En) => "Difficulty (every level completes a five when it can)",
            (Self::AboutDifficulty, Lang::Ja) => "難しさ (どの難しさでも五を作れる手は必ず打ちます)",
            (Self::AboutEasy, Lang::En) => "Easy: 1 move deep in 30 ms; random pick from its top 5; blocks 70% of fives.",
            (Self::AboutEasy, Lang::Ja) => "やさしい: 1 手読み (30 ms)．上位 5 手から無作為に選び，五を止めるのは 7 割．",
            (Self::AboutNormal, Lang::En) => "Normal: alpha-beta search up to 4 moves ahead, at most 300 ms per move.",
            (Self::AboutNormal, Lang::Ja) => "ふつう: 1 手あたり 300 ms まで，最大 4 手先まで読みます．",
            (Self::AboutStrong, Lang::En) => "Strong: up to 6 moves ahead in 1 s, plus a VCF search for wins by fours.",
            (Self::AboutStrong, Lang::Ja) => "つよい: 1 秒で最大 6 手先まで読み，四の連続で勝ち切る手 (VCF) も探します．",
            (Self::AboutControls, Lang::En) => "Controls",
            (Self::AboutControls, Lang::Ja) => "操作",
            (Self::AboutControlPlay, Lang::En) => "Arrows select   Enter place   h hint   e evaluation   s save record",
            (Self::AboutControlPlay, Lang::Ja) => "矢印 選択   Enter 置く   h ヒント   e 評価   s 棋譜を保存",
            (Self::AboutControlGame, Lang::En) => "n new game   t / Esc title   q quit",
            (Self::AboutControlGame, Lang::Ja) => "n 新しい対局   t / Esc タイトルへ   q 終了",
            (Self::AboutControlTitle, Lang::En) => "Title: d difficulty  f first  r rule  z board size  l language  a About",
            (Self::AboutControlTitle, Lang::Ja) => "タイトル: d 難易度  f 先手  r ルール  z 盤  l 言語  a このゲームについて",
            (Self::AboutVersion, Lang::En) => "Version",
            (Self::AboutVersion, Lang::Ja) => "バージョン",
            (Self::AboutRepository, Lang::En) => "Repository",
            (Self::AboutRepository, Lang::Ja) => "リポジトリ",
            (Self::AboutBack, Lang::En) => "Esc / a / q: back to the title",
            (Self::AboutBack, Lang::Ja) => "Esc / a / q: タイトルへ戻る",
            (Self::GraphicsDisabled, Lang::En) => "images are turned off with --graphics off",
            (Self::GraphicsDisabled, Lang::Ja) => "--graphics off により画像を出しません",
            (Self::GraphicsNotTerminal, Lang::En) => "standard input or output is not a terminal",
            (Self::GraphicsNotTerminal, Lang::Ja) => "標準入力か標準出力が端末ではありません",
            (Self::GraphicsMultiplexerAuto, Lang::En) => "auto does not draw images inside tmux or screen; pick one with --graphics",
            (Self::GraphicsMultiplexerAuto, Lang::Ja) => "tmux や screen の中では auto で画像を描きません．--graphics で方式を選んでください",
            (Self::GraphicsDetected, Lang::En) => "detected from the terminal's reply:",
            (Self::GraphicsDetected, Lang::Ja) => "端末の応答から判定:",
            (Self::GraphicsExplicit, Lang::En) => "chosen with --graphics",
            (Self::GraphicsExplicit, Lang::Ja) => "を --graphics で指定",
            (Self::GraphicsExplicitWindowSize, Lang::En) => "the chosen protocol uses a cell size derived from the window size",
            (Self::GraphicsExplicitWindowSize, Lang::Ja) => "指定の方式で，ウィンドウの大きさから求めた 1 セルの画素数を使います",
            (Self::GraphicsNoImageProtocol, Lang::En) => "the terminal answered but supports no image protocol",
            (Self::GraphicsNoImageProtocol, Lang::Ja) => "端末は応答しましたが，画像の方式に対応していません",
            (Self::GraphicsQueryUnavailable, Lang::En) => "the terminal did not answer the image capability query",
            (Self::GraphicsQueryUnavailable, Lang::Ja) => "画像機能の問い合わせに端末から応答がありませんでした",
            (Self::GraphicsMissingCellSize, Lang::En) => "could not work out the cell size in pixels",
            (Self::GraphicsMissingCellSize, Lang::Ja) => "1 セルの画素数が分かりませんでした",
            (Self::GraphicsModeLabel, Lang::En) => "Protocol",
            (Self::GraphicsModeLabel, Lang::Ja) => "方式",
            (Self::GraphicsCellPixelsLabel, Lang::En) => "Cell size",
            (Self::GraphicsCellPixelsLabel, Lang::Ja) => "セルの画素数",
            (Self::GraphicsReasonLabel, Lang::En) => "Reason",
            (Self::GraphicsReasonLabel, Lang::Ja) => "理由",
            (Self::Yes, Lang::En) => "yes",
            (Self::Yes, Lang::Ja) => "あり",
            (Self::No, Lang::En) => "no",
            (Self::No, Lang::Ja) => "なし",
            (Self::GraphicsDemoHint, Lang::En) => "Press any key to go back",
            (Self::GraphicsDemoHint, Lang::Ja) => "何かキーを押すと戻ります",
            (Self::GraphicsUnavailable, Lang::En) => "No image is drawn",
            (Self::GraphicsUnavailable, Lang::Ja) => "画像は描きません",
            (Self::BackOne, Lang::En) => "Back one",
            (Self::BackOne, Lang::Ja) => "1 手戻る",
            (Self::Beginning, Lang::En) => "Start",
            (Self::Beginning, Lang::Ja) => "先頭へ",
            (Self::Analyzing, Lang::En) => "Analyzing…",
            (Self::Analyzing, Lang::Ja) => "解析中…",
            (Self::Estimate, Lang::En) => "estimate:",
            (Self::Estimate, Lang::Ja) => "推定:",
            (Self::Ahead, Lang::En) => "ahead",
            (Self::Ahead, Lang::Ja) => "優勢",
            (Self::Even, Lang::En) => "even",
            (Self::Even, Lang::Ja) => "互角",
            (Self::Behind, Lang::En) => "behind",
            (Self::Behind, Lang::Ja) => "劣勢",
            (Self::Blunder, Lang::En) => "blunder",
            (Self::Blunder, Lang::Ja) => "悪手",
            (Self::Blunders, Lang::En) => "Blunders",
            (Self::Blunders, Lang::Ja) => "悪手の数",
            (Self::HintsUsed, Lang::En) => "Hints",
            (Self::HintsUsed, Lang::Ja) => "ヒント",
        }
    }
}

/// 画像方式の判定理由（[`GraphicsReason`]）を英日の文言にする．共通 crate は文言を持たない．
pub trait GraphicsReasonText {
    fn text(self, lang: Lang) -> String;
}

impl GraphicsReasonText for GraphicsReason {
    fn text(self, lang: Lang) -> String {
        match self {
            Self::Disabled => Msg::GraphicsDisabled.text(lang).to_owned(),
            Self::NotTerminal => Msg::GraphicsNotTerminal.text(lang).to_owned(),
            Self::MultiplexerAuto => Msg::GraphicsMultiplexerAuto.text(lang).to_owned(),
            Self::Detected(mode) => format!("{} {mode}", Msg::GraphicsDetected.text(lang)),
            Self::Explicit(mode) => format!("{mode} {}", Msg::GraphicsExplicit.text(lang)),
            Self::ExplicitWithWindowSize => Msg::GraphicsExplicitWindowSize.text(lang).to_owned(),
            Self::NoImageProtocol => Msg::GraphicsNoImageProtocol.text(lang).to_owned(),
            Self::QueryUnavailable => Msg::GraphicsQueryUnavailable.text(lang).to_owned(),
            Self::MissingCellSize(mode) => format!("{mode}: {}", Msg::GraphicsMissingCellSize.text(lang)),
        }
    }
}
