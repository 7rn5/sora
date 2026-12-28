# sora

**sora** は、Rust と WebAssembly で動作するスピードキューブ向けタイマーです。計測、スクランブル生成、試技履歴、セッション管理、統計、アルゴリズム練習、データのインポート／エクスポートをブラウザー内で扱います。

## 特徴
- Rust + Leptos CSRを中心にしたクライアントサイドアプリケーション
- 17種類のパズル形式に対応したTNoodle Rustポート
- メイン画面のスクランブル生成をWeb Workerで実行
- `performance.now()` を使った単調時計ベースの時間計測
- IndexedDB + Postcardによるローカル保存
- アプリ独自の2,000件履歴上限を撤廃
- セッション別履歴、複数の平均値、PB、区間統計
- OLL / PLL / F2Lなどのアルゴリズム復習、XP、レベル、習得マイルストーン
- JSON / CSV / TXTのバックアップ・入出力
- 設定画面からの保存容量確認、履歴削除、全データ削除

## 技術構成
| 領域 | 実装 |
|---|---|
| 言語 | Rust 2021 |
| ブラウザー実行環境 | WebAssembly |
| UI | Leptos 0.8 CSR |
| ブラウザー連携 | wasm-bindgen、web-sys、js-sys |
| スクランブル | vendored tnoodle-rs 0.1.1 |
| 生成の分離 | Web Worker + Worker側WASM |
| データ形式 | Serde、Postcard、JSON、CSV |
| ローカル保存 | IndexedDB（Postcardバイナリ） |
| ビルド | Cargo、Trunk |
| テスト | Rust unit tests、TNoodle fixture差分テスト |

機能ロジックはRustで実装しています。IndexedDBとWorkerの接続には小さなinline JavaScriptブリッジを使用します。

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

## 主な機能
- Spaceキーで開始／停止、インスペクション、+2 / DNF、最大20フェーズの区間計測
- スクランブル図、履歴、カスタム入力、保存ライブラリ
- 記録の検索、並べ替え、編集、ペナルティ変更、複数選択
- セッションの作成・分割・統合
- AO5〜AO1000、平均、中央値、標準偏差、TPS、PB推移、区間統計
- アルゴリズムの間隔復習とXP・レベル・習得認定
- JSON、Sora CSV、csTimer、Twisty Timer、アルゴリズムCSVの入出力
- RGB配色のバックアップ、背景画像を除外した設定の復元
- ブラウザー内 `window.sora` API

詳細は [機能一覧](docs/FEATURES.md)、[アーキテクチャ](docs/ARCHITECTURE.md)、[APIリファレンス](docs/API.md)、[制約と改善候補](docs/LIMITATIONS.md)、[利用規約](public/terms.html) を参照してください。

## データ保存とバックアップ
試技履歴と設定はサーバーではなく、現在のブラウザーのIndexedDBに保存されます。試技履歴にアプリ独自の件数上限はありませんが、保存可能量はブラウザーの保存枠と端末の空き容量に依存します。履歴はPostcard形式で100件単位のチャンクに分けてIndexedDBへ保存します。チャンク群の置き換えは単一トランザクションで行い、旧形式の履歴は新形式への保存が完了してから整理します。

設定画面の「データ管理」から保存内容の件数・容量確認、JSONバックアップ、履歴だけの削除、全データ削除ができます。全削除前には確認が必要です。

JSONバックアップはバージョン2で、配色を数値RGB（r / g / b）で保存します。非画像設定も保存しますが、タイマー背景画像は含めません。旧バージョン1のバックアップも復元できます。サイトデータ消失に備えて、バックアップを別の場所にも保管してください。

## ブラウザーAPI
既存の同期APIは互換性のため維持しています。外部JavaScriptからスクランブルを生成する場合は、メインスレッドを占有しない次の非同期APIを推奨します。

```js
const scrambles = await window.sora.generateScramblesAsync("333", 10);
```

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

Trunkが表示するローカルURLをブラウザーで開いてください。

## チェックコマンド
```sh
cargo fmt --all -- --check
cargo test --all-targets
trunk build --release
```

cargo testにはRust unit testsと、Java TNoodleの記録済みfixtureと比較する統合テストが含まれます。

## ライセンス
ルートのLICENSEとvendor/tnoodle-rs/LICENSEを確認してください。vendored TNoodle RustポートはGPL-3.0-or-laterです。
