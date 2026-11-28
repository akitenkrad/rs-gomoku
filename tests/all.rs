//! 結合テストの入口．テストは `tests/all/` に置き，ここに `mod` で足す（実行ファイルを増やさない）．

#[path = "all/about.rs"]
mod about;

#[path = "all/ai.rs"]
mod ai;

#[path = "all/app_i18n.rs"]
mod app_i18n;

#[path = "all/app_ui.rs"]
mod app_ui;

#[path = "all/cli.rs"]
mod cli;

#[path = "all/game.rs"]
mod game;

#[path = "all/graphics.rs"]
mod graphics;

#[path = "all/i18n.rs"]
mod i18n;

#[path = "all/record.rs"]
mod record;

#[path = "all/record_i18n.rs"]
mod record_i18n;

#[path = "all/regression.rs"]
mod regression;

#[path = "all/search.rs"]
mod search;

#[path = "all/ui_images.rs"]
mod ui_images;

#[path = "all/ui_regression.rs"]
mod ui_regression;

#[path = "all/analysis.rs"]
mod analysis;

#[path = "all/result_app.rs"]
mod result_app;

#[path = "all/result_screen.rs"]
mod result_screen;

#[path = "all/result_images.rs"]
mod result_images;
