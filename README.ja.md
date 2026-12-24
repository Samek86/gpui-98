# gpui-98

[English](README.md) | **日本語** | [한국어](README.ko.md)

「あの頃のウィンドウを、そのまま Rust で。」

[GPUI](https://gpui.rs) 向けの Windows 98 UI キットです。ピクセル単位の
ベベル、クラシックなコントロール群、そして当時のシステムカラースキームを
そのまま再現し、Rust のデスクトップアプリをあの見た目のまま簡単に
作れるようにします。

![エクスプローラサンプル（Windows 実機）](captures/explorer-details-windows.png)

GPUI Kit が洗練されたモダンなデザインシステムだとすれば、gpui-98 は
その正反対です。銀色 `#c0c0c0`、紺色のタイトルグラデーション、1px の
ベベル、点線のフォーカス矩形、分割されたプログレスバー、そして
どこにもホバーの光沢はありません。GPUI Kit の無装飾な `gpui-base`
プリミティブの上に構築し、見た目のすべてを自前で描画します。
Microsoft のアセットは一切含まず、アイコンはすべて同じ形に描き起こした
オリジナルのピクセルアートです。

![コンポーネントギャラリー（Windows 実機）](captures/gallery-windows.png)

## ステータス

初期段階（0.1）ですが、コントロールのインベントリは完成しています。
以下に挙げるクラシックコントロールはすべて実装済みで、各コントロールの
注記と既知の制限は [docs/controls.md](docs/controls.md) にあります。
寸法とその出典は [docs/metrics.md](docs/metrics.md)、エクスプローラ
サンプルを実物の Windows 98 Explorer と照合した監査結果は
[docs/explorer-fidelity.md](docs/explorer-fidelity.md)、フォント再現に
ついて（何が同一にできて何ができないか、その理由も含め）は
[docs/font.md](docs/font.md) にまとめています。

- **標準コントロール**: ウィンドウクローム、メニューバー＋
  コンテキストメニュー、ツールバー、ボタン、チェックボックス
  （3 状態対応）、ラジオボタン、グループボックス、ラベル、テキスト
  ボックス（単一行／複数行／パスワード）、編集可能コンボボックス、
  リストボックス、タブコントロール、プログレスバー（分割／スムーズ）、
  ステータスバー、スクロールバー、ツールチップ、アイコン／
  ピクチャボックス。
- **コモンコントロール (comctl32)**: TreeView、ListView（大きい
  アイコン／小さいアイコン／一覧／詳細）＋ヘッダー、TrackBar、UpDown、
  Rebar、HotKey、Animation、DateTimePicker、MonthCal、IPAddress、Pager、
  ComboBoxEx。
- **拡張コントロール**: SplitButton / DropDownButton、Expander、
  ToggleButton / ToggleSwitch、AutoCompleteBox、SplitView / GridSplitter、
  Carousel、DataGrid、ColorPicker、Dock パネル、PropertyGrid、Shape、
  Timer。
- **ダイアログ**: MessageBox、InputBox、バージョン情報、フォント、色、
  ファイルを開く／保存、検索／置換、印刷、ページ設定、フォルダの参照。
- **シェル**（`shell` フィーチャー）: デスクトップ、タスクバー、
  スタートメニュー、トレイ＋時計、MDI クライアント／子ウィンドウ。
- **カラースキーム**: クラシックな 14 種すべて — Classic、Standard、
  Brick、Wheat、Marine、Sprouce、Plum、Rose、Storm、Desert、Eggplant、
  StarsAndStripes、Pumpkin、Maple — Win32 の `SystemColors` トークン名の
  まま、スキーム表とピクセル単位で照合済みです。

![カラースキーム 14 種](captures/batch-f-schemes.png)

## 使い方

まだ crates.io には公開していません。git から依存してください。

```toml
[dependencies]
gpui-98 = { git = "https://github.com/Samek86/gpui-98" }
```

```rust
use gpui_98::prelude::*;

struct Hello;

impl Render for Hello {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        let scheme = Scheme::CLASSIC;
        ClassicWindow::new("メモ帳", scheme)
            .child(Button::new("ok", "&OK", scheme).default(true))
    }
}

fn main() {
    gpui_98::application().run(|cx| {
        gpui_98::init(cx);
        gpui_98::open_window("メモ帳", cx, |_, cx| cx.new(|_| Hello)).detach();
    });
}
```

ラベルには Win32 のアクセスキー表記が使えます。`"ファイル(&F)"` や
`"&File"` と書けば、キー文字に自動で下線が引かれます。

### サンプル

```sh
cargo run --example gallery                  # 全コントロールをページ表示
cargo run --example explorer -- [start-dir]  # 実働エクスプローラ
cargo run --example minesweeper              # 遊べるマインスイーパ
cargo run --example notepad -- [file]        # 実働メモ帳
cargo run --example desktop                  # デスクトップシェルデモ
```

ギャラリーはインベントリ全体（コア、comctl32、拡張、ダイアログ、
シェル、スキーム、日付コントロール）をページ送りで確認できます。
エクスプローラサンプルはツリー、4 つの表示モード、アドレスバー、
履歴、コンテキストメニューを備えた実働ファイルブラウザです。
コピー／切り取り／貼り付け（Ctrl+C/X/V）、インライン名前変更（F2）、
新しいフォルダ、確認後のごみ箱への削除、ツリー／一覧のフォルダへの
ドラッグ＆ドロップ（移動、Ctrl でコピー）が実ファイルに対して
動作します。マインスイーパは LED カウンター、スマイルボタン、
3 段階の難易度、旗／？マーク、左右同時クリック、初手安全まで
含めて実際に遊べます。メモ帳はクラシックなファイルダイアログで
実ファイルを開いて保存でき、検索／置換、右端で折り返す、
行・列ステータスバー、フォントダイアログの適用まで動きます。
デスクトップデモは青緑のデスクトップアイコン、スタートメニューと
時計付きタスクバー、ドラッグできるミニウィンドウでシェル部品を
組み合わせたものです。サンプルの UI は上のスクリーンショットの
とおり日本語です。

![デスクトップシェルデモ](captures/desktop.png)

![マインスイーパサンプル](captures/minesweeper.png)

### テキスト描画

デフォルトでは、クラシックなフォントスタック（Tahoma、次いで
MS UI Gothic / Gulim、11px）の上でグレースケールアンチエイリアス描画を
行います。似た字形で滑らかな縁、サブピクセルの色にじみはありません。
これはあくまで「似たフォント」による近似であり、当時のビットマップの
質感そのものではありません。ラテン文字は MS Sans Serif ではなく
Tahoma で、Microsoft のフォントは名前で参照するだけで同梱はしません。

正確な 1 ビットのエイリアス（ビットマップ）質感は明示的なオプトイン
です。`aliased-text` フィーチャーと `gpui_98::init_aliased` を使います
（ギャラリーでは `--features aliased-text` と `GPUI98_ALIASED=1`）。
これには GPUI への小さなパッチが必要です
（`patches/gpui-aliased-text.patch`、このリポジトリ自身のビルド用に
`vendor/gpui` へ同梱）。ここで宣言したパッチは下流のクレートには
伝播しないため、`aliased-text` を使うアプリケーションは、自分の
ワークスペースの `Cargo.toml` に同じ `[patch.crates-io]` エントリを
追加する必要があります。パッチがなければフィーチャーはコンパイル
できません（意図的な仕様です）。詳しい分析と下流向けのスニペットは
[docs/font.md](docs/font.md) を参照してください。

## デザインルール

- ベベルは辺ごとに塗る 1px の矩形です。ぼかしなし、角丸なし
  （タブとラジオボタンを除く）、影なし。
- プッシュボタンにホバー状態はありません。ツールバーとメニューの
  項目だけが、当時と同じ細い浮き出しベベルをホバーで表示します。
- UI スケーリングは整数倍のみ（1x/2x/3x）。HiDPI でも 1px の線が
  ぼやけません。
- カラートークンは Win32 の `SystemColors` 名のままです。スキームは
  Windows が使っていた表そのものです。

## 制限事項

- フォントはデフォルトでは「似ている」もので同一ではありません
  （上記）。1 ビット質感はオプトインで、ワークスペース側に GPUI
  パッチが必要です。
- 一部のコントロールは意図的に部分的です（例: Header の列ドラッグ
  リサイズなし、Dock のドラッグ再ドッキングなし、MDI の最小化／
  最大化はコールバックのみ）。詳細は
  [docs/controls.md](docs/controls.md) に列挙しています。
- エクスプローラサンプルは実ファイル操作を行いますが、元に戻す、
  複数選択、ショートカット作成はありません。ファイルクリップボードは
  内部優先で、OS のファイルマネージャでコピーしたファイルは GPUI が
  読み取れる環境では貼り付けできます（Windows の CF_HDROP 読み取りは
  動作）。ただし GPUI の Windows クリップボードは書き込み時に
  ファイルパスを無視するため、サンプルからエクスプローラへの
  コピーは Windows ではまだできません。

## クレジット

BAndysc さんの [Classic.Avalonia](https://github.com/BAndysc/Classic.Avalonia)
と [AvaloniaVisualBasic6](https://github.com/BAndysc/AvaloniaVisualBasic6)
（MIT）に着想を得ました。ありがとうございます。スキームの値と
ボーダースタイルのインベントリはそこから移植しています。ベベルの辺の
順序は WPF Classic テーマ（MIT、.NET Foundation）に従います。
`vendor/gpui` は gpui 0.3.0 クレートを切り詰めてパッチしたコピーです
（Zed Industries、Apache-2.0。`vendor/README.md` を参照）。
Microsoft とは無関係です。

## ライセンス

MIT OR Apache-2.0（`LICENSE-MIT` / `LICENSE-APACHE` を参照）。
`vendor/gpui` は自身のライセンスファイルのもと Apache-2.0 のままです。
