[English](replay.md) | **日本語**

# 棋譜とリプレイ

rs-gomoku はテキスト形式の棋譜ファイル（`.gmkrec`）から対局を再生できます．棋譜は手で書いても，別のプログラムで生成しても，自分の対局から保存してもかまいません．リプレイは録画にも使えるように作ってあり，一定の間隔で自動再生し，最後まで再生したら自動で終了できます．

## 棋譜の再生

```sh
rs-gomoku replay examples/records/black-wins-15.gmkrec
```

盤のサイズとルールは棋譜に書かれたものを使います．

| オプション | 説明 |
|---|---|
| `<FILE>` | 棋譜ファイル．`-` で標準入力から読む |
| `--interval <INTERVAL>` | 自動再生の 1 手あたりの間隔（ミリ秒．既定 `1500`．石が現れるアニメーションより短い値は，その長さに切り上げ） |
| `--paused` | 一時停止の状態で開始 |
| `--exit-on-end` | 終局した棋譜の最後まで再生したら，3 秒後に終了 |
| `--print` | TUI を起動せず，着手と最終盤面をテキストで出力 |
| `--lang <LANG>` | 表示言語．`en`（既定）か `ja`．`--print` の出力にも効く |
| `--graphics <MODE>` | 端末の画像方式．`auto`（既定），`kitty`，`sixel`，`iterm2`，`off`（[端末の画像](gameplay.ja.md#端末の画像) を参照）．`--print` は端末に問い合わせないので無視する |

ファイルが読めない場合や棋譜に誤りがある場合は，TUI を起動する前に問題点（行番号付き）を標準エラーに出し，終了コード 1 で終わります．

### リプレイ中の操作

| キー | 動作 |
|---|---|
| `Space` | 再生 / 一時停止 |
| `→` / `l` | 1 手進む（アニメーション付き） |
| `←` / `h` | 1 手戻る |
| `g` / `Home` | 先頭へ |
| `G` / `End` | 末尾へ |
| `+` / `-` | 速く / 遅く（1 段 250 ms） |
| `e` | 評価パネルの表示切替 |
| `t` | リプレイを抜けてタイトル画面へ |
| `q` / `Esc` / `Ctrl-C` | 終了 |

ステータス欄には再生中かどうか，手数（`k/N`），現在の間隔を表示します．画面下の操作の行には `g/G` と `t` を表示します．

### 結果画面

棋譜の最後まで進むと，自分で指した対局の後と同じく右の列全体が結果の枠になります（[結果画面](gameplay.ja.md#結果画面) を参照）．勝者の名前か引き分け（途中で終わる棋譜では「棋譜の終わり」），最終局面の縮図（画像のとき），手数・盤の大きさ・ルールのカード，**先手**（黒）の側から見た評価の推移の帯（推定）と悪手の印，凡例，名前ごとの悪手の数を出します．帯は終局時に 1 回だけ別スレッドで求め（出るまでは «解析中…»），最後の局面から離れると捨て，戻ったときに求め直します．

| 結果画面のキー | 動作 |
|---|---|
| `←` | 1 手戻る（右の列の情報の枠が戻る） |
| `g` | 先頭へ |
| `t` | タイトル画面へ |
| `q` | 終了 |

### タイトル画面へ移る

`t`（リプレイの途中でも結果画面でも）でリプレイを抜け，通常の対局モードのタイトル画面を開きます．`Enter` でそのまま CPU との普通の対局を始められます．棋譜から持ち込んだ盤の大きさ・ルール・先手は通常の起動の既定（15 路・自由ルール・あなたが先手）に戻し，置く途中の石・紙吹雪・結果の帯・計算中の推定は持ち越しません．`Esc` と `q` はこれまでどおりリプレイを終了します．

### テキスト出力

`--print` は棋譜を検査し，すべての着手と，最終盤面（`X` = 黒，`O` = 白），結果を出力します．

```sh
rs-gomoku --lang ja replay examples/records/small-9.gmkrec --print
```

```text
手数 1: Bob 黒 e5
手数 2: Alice 白 e4
...
手数 5: Bob 黒 d4

. . . . . . . . .
. . . . . . . . .
. . . . . . . . .
. . . X O . . . .
. . . X X O . . .
. . . . . . . . .
. . . . . . . . .
. . . . . . . . .
. . . . . . . . .
結果: 未終局
```

## 自分の対局を保存する

対局中または結果画面で `s` を押すと，現在の対局を `gomoku-<unix 秒>.gmkrec` として保存します．保存先はカレントディレクトリです．`--record-dir <DIR>` を付けて起動すると変えられます．

```sh
rs-gomoku --record-dir ~/gomoku-records
```

保存した棋譜には既定の名前を書きません．そのため英語では You / CPU，日本語では あなた / CPU と表示されます．名前を付けるには `human` / `cpu` の行を追加します．

## `.gmkrec` 形式

棋譜は UTF-8 のテキストで，`key = value` 形式のヘッダの後に，1 行 1 手で着手を並べます．

```text
# rs-gomoku record v1
size  = 15         # 7..19                 (default: 15)
rule  = freestyle  # freestyle | standard  (default: freestyle)
first = human      # human | cpu           (default: human; the first player plays Black)
human = Alice      # optional display name of the "human" side (default: You / あなた)
cpu   = Bob        # optional display name of the "cpu" side   (default: CPU)

h8                 # move: column letter + row number, row 1 at the top
I9                 # case-insensitive
```

規則:

- `#` 以降はコメント，空行は無視します．
- ヘッダのキーは最初の着手より前にだけ書けます．未知のキー・重複したキー，7〜19 以外のサイズはエラーです．
- 着手は `first` から交互で，`first` が黒を持ちます．座標は [盤のサイズと座標](gameplay.ja.md#盤のサイズと座標) を参照してください．
- `human` と `cpu` は 2 つの陣営を表すだけです．リプレイでは指定した名前で表示するので，任意の 2 人の対局を記録できます．
- 盤外の点・埋まっている点への着手と，終局後の着手はエラーです．終局前で終わる棋譜は許されます．

[`examples/records/`](../examples/records/) のサンプル棋譜:

| ファイル | 内容 |
|---|---|
| `black-wins-15.gmkrec` | 15 × 15，自由ルール．黒が四三で勝つ |
| `small-9.gmkrec` | 9 × 9 の盤での短い対局 |
| `overline-standard.gmkrec` | 9 × 9，標準ルール．長連ができても対局が続く |
| `unfinished.gmkrec` | 途中で終わる棋譜 |

## 録画する

リプレイを使えば同じ対局を何度でも再現できるので，録画のやり直しも簡単です．録画する端末は盤に足りる大きさにしてください（[端末の要件](gameplay.ja.md#端末の要件) を参照）．

[asciinema](https://asciinema.org) の場合:

```sh
asciinema rec -c "rs-gomoku replay game.gmkrec --exit-on-end" gomoku.cast
```

[VHS](https://github.com/charmbracelet/vhs) の場合は，次のようなテープファイルを使います．

```text
Output gomoku.gif
Set Width 1400
Set Height 800
Type "rs-gomoku replay game.gmkrec --interval 1000 --exit-on-end --graphics off"
Enter
Sleep 30s
```

`--exit-on-end` は最終盤面と結果を 3 秒間表示してから終了するので，録画がきれいに終わります．VHS では必ず `--graphics off` を付けてください．VHS は画像の問い合わせに Sixel 端末として応答しますが，その録画には画像が映りません．録画しながら手動で 1 手ずつ進めたい場合は，代わりに `--paused` を使ってください．
