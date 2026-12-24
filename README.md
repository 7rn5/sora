# sora

**sora** は、Rust と WebAssembly で動作するスピードキューブ向けタイマーです。計測だけでなく、スクランブル生成、試技履歴、セッション管理、統計、アルゴリズム練習、データのインポート／エクスポートをブラウザー内で扱います。

## 特徴

- Rust + Leptos CSR を中心にしたクライアントサイドアプリケーション
- WebAssembly 上で動作するタイマー・統計・スクランブル処理
- 17種類のパズル形式に対応した TNoodle Rust ポートによるスクランブル生成
- performance.now() を使った単調時計ベースの時間計測
- IndexedDB + Postcard によるローカル保存
- セッション別の履歴と、複数の平均値・PB・区間統計
- OLL / PLL / F2L などのアルゴリズムライブラリと復習スケジューリング
- JSON / CSV / TXT のバックアップ・入出力

## 技術構成

| 領域 | 実装 |
|---|---|
| 言語 | Rust |
| ブラウザー実行環境 | WebAssembly |
| UI | Leptos 0.8 CSR |
| ブラウザー連携 | wasm-bindgen、web-sys、js-sys |
| スクランブル | vendored tnoodle-rs 0.1.1 |
| データ形式 | Serde、Postcard、JSON、CSV |
| ローカル保存 | IndexedDB（Postcard バイナリ） |
| ビルド | Cargo、Trunk |
| テスト | Rust unit tests、TNoodle fixture 差分テスト |

アプリケーションの状態管理、タイマー、統計、スクランブル処理、インポート／エクスポートは Rust で実装しています。IndexedDB との非同期接続には src/storage.rs 内に小さな JavaScript ブリッジがあります。これはブラウザーの保存 API を呼び出すための接着コードであり、タイマーや統計などの機能ロジックを JavaScript に移したものではありません。

## 対応パズル

| キー | 表示名 |
|---|---|
| 222 | 2×2 |
| 333 | 3×3 |
| 333oh | 3×3 OH |
| 444 | 4×4 |
| 555 | 5×5 |
| 666 | 6×6 |
| 777 | 7×7 |
| pyram | Pyraminx |
| skewb | Skewb |
| minx | Megaminx |
| clock | Clock |
| sq1 | Square-1 |
| fto | FTO |
| 333ni | 3×3 BLD |
| 333fm | 3×3 FMC |
| 444ni | 4×4 BLD |
| 555ni | 5×5 BLD |

これはアプリが受け付ける17個のパズルキーの一覧です。各キーのスクランブル仕様と Java TNoodle との互換性は、vendored ライブラリの由来・差分説明・fixture テストも合わせて確認してください。

## 主な機能

- Space キーの押下／解放で開始し、Space キーまたは画面操作で停止するタイマー
- 任意のインスペクション、+2 / DNF、最大20フェーズの区間計測
- スクランブル図、スクランブル履歴、カスタムスクランブル、保存ライブラリ
- 手動タイム入力、記録の編集、検索、並べ替え、ペナルティ変更、複数選択操作
- セッションの作成・名前変更・削除・統合・最新記録の分割
- 単発、平均、中央値、標準偏差、TPS、DNF率、PB推移、練習日数、区間統計
- アルゴリズムの保存、カテゴリ検索、復習期限、Again / Hard / Good / Easy 評価
- JSON バックアップ、Sora CSV、csTimer JSON、Twisty Timer CSV、アルゴリズム CSV の入出力
- 白黒を初期値とする配色、色の個別設定、タイマー背景画像、コンパクト表示、振動機能
- ブラウザー内で呼び出せる window.sora スクランブル API

詳細は [機能一覧](docs/FEATURES.md)、[アーキテクチャ](docs/ARCHITECTURE.md)、[API リファレンス](docs/API.md)、[制約と改善候補](docs/LIMITATIONS.md) を参照してください。

## データ保存について

試技履歴と設定はサーバーではなく、現在のブラウザーの IndexedDB に保存されます。履歴やスクランブル手順は Postcard でバイナリ化し、一般的な回転記号の多くは1トークン1バイトで格納します。LocalStorage は旧バージョンの JSON / Base64 Postcard データを移行するためにのみ参照します。

この構成にはアカウント登録やクラウド同期はありません。ブラウザーのサイトデータ削除や保存領域の消失に備え、定期的に JSON バックアップをエクスポートしてください。バックアップ対象は試技・セッション・保存スクランブル・アルゴリズムです。配色、背景画像、タイマーの各種設定や目標値は JSON バックアップに含まれません。

## 開発環境

必要なもの:
- stable Rust toolchain
- wasm32-unknown-unknown target
- Trunk

```sh
rustup target add wasm32-unknown-unknown
cargo install --locked trunk
trunk serve
```

Trunk が表示するローカル URL をブラウザーで開いてください。

## チェックコマンド

```sh
cargo fmt --all -- --check
cargo test --all-targets
trunk build --release
```

cargo test --all-targets には Rust モジュールの unit tests と、Java TNoodle の記録済み fixture と比較する統合テストが含まれます。後者は TNoodle の17個の registry entry を対象にしています。

## ライセンス

ルートの LICENSE と vendor/tnoodle-rs/LICENSE を確認してください。vendored TNoodle Rust ポートは GPL-3.0-or-later です。