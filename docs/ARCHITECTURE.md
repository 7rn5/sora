# アーキテクチャ

## 1. 全体像
sora は Rust を中心にしたクライアントサイド Web アプリケーションです。Rust を WebAssembly にコンパイルし、Leptos CSR が DOM とリアクティブ状態を構築します。サーバー API やユーザーアカウントを必要とせず、試技・設定は利用中のブラウザーに保存します。

```text
index.html
   │
   ▼
src/main.rs
   │  IndexedDB から初期データを非同期ロード
   ▼
storage::load_initial_data()
   │
   ▼
Leptos mount_to_body()
   │
   ▼
app::App()
   ├── api::install_global_api() ── window.sora
   ├── タイマー状態・入力イベント
   ├── スクランブル表示・操作
   ├── 履歴・セッション・統計
   └── 設定・インポート／エクスポート
```

初期データの読み込みが完了してから Leptos をマウントします。これにより、起動直後に空の初期値で画面を描画してから履歴を後追いで差し替える構成を避けています。

## 2. 技術スタック
| 領域 | 技術 |
|---|---|
| 言語 | Rust 2021 edition |
| UI | Leptos 0.8 CSR |
| ブラウザー実行 | wasm32-unknown-unknown |
| Rust / JavaScript 境界 | wasm-bindgen、js-sys、web-sys |
| シリアライズ | Serde、serde_json、Postcard |
| スクランブル | ローカル vendor の tnoodle-rs 0.1.1 |
| 保存 | IndexedDB |
| 開発・ビルド | Cargo、Trunk |
| テスト | Cargo unit tests、TNoodle fixture 比較 |

アプリの機能ロジックは Rust です。ただし IndexedDB の Promise、トランザクション、同一キー書き込みキューを扱うため、src/storage.rs に wasm-bindgen の inline_js ブリッジがあります。したがって JavaScript が一切存在しない構成ではありません。

## 3. Rust モジュール
| ファイル | 責務 |
|---|---|
| src/main.rs | panic hook、初期データのロード、Leptos のマウント |
| src/lib.rs | Rust モジュール公開と WASM 専用モジュールの条件付きコンパイル |
| src/app.rs | ページ、Leptos signal、イベント処理、タイマー制御、履歴操作、セッション、統計画面、設定画面 |
| src/models.rs | Solve、Penalty、Session、SavedScramble、SavedAlgorithm、バックアップ構造、履歴検証 |
| src/preferences.rs | 設定データ、デフォルト値、保存時の整合性検証、旧配色移行 |
| src/timer.rs | 経過時間の安全な計算、時間の書式化・解析、インスペクション判定 |
| src/scramble.rs | パズル一覧、生成、シード付き生成、検証、SVG 描画 |
| src/compact_scramble.rs | スクランブル文字列の可逆なバイト列エンコード |
| src/storage.rs | IndexedDB、Postcard 保存、旧形式からの移行、非同期書き込み |
| src/stats.rs | 平均、ローリング平均、PB、TPS、活動日数、区間統計、セッション比較 |
| src/training.rs | アルゴリズム復習評価と次回期限の計算 |
| src/export.rs | JSON バックアップ、CSV、csTimer / Twisty Timer の解析、ダウンロード |
| src/api.rs | wasm-bindgen 公開関数と window.sora の登録 |

UI と多数のイベント処理は src/app.rs に集約されています。機能単位のロジックは上記モジュールへ分かれていますが、画面構造と状態の結合度は高い状態です。

## 4. 起動とリアクティブ状態
1. main.rs が console_error_panic_hook を設定します。
2. storage::load_initial_data() が試技と設定を並列で読み込みます。
3. Leptos が App をマウントします。
4. App の初期化で api::install_global_api() が呼ばれ、window.sora を登録します。
5. App がページ状態、現在のパズル、試技、設定、タイマー状態などを signal で保持します。

画面遷移はブラウザーの URL ルーティングではなく、Page enum の状態切り替えで行います。

## 5. タイマーの計時方式
### 単調時計
計測開始時に performance.now() を保存し、表示更新時や停止時に次の差を計算します。
```text
elapsed_ms = performance.now() - started_at
```
経過時間を16msずつ加算する方式ではありません。16ms の setInterval は画面表示、メトロノーム、インスペクション振動などを更新するためのもので、実際の時間計測は単調時計の差から求めます。

試技の保存日時には Date.now() を使用します。計測用の単調時計と、カレンダー上の日時を分けています。

### タイマー状態
TimerPhase は Idle、Armed、Inspection、Running、Stopped を表します。Space キーの押下で Armed にし、解放時に開始処理へ進みます。インスペクションが有効なら Inspection を経由します。

インスペクションは15秒以上で +2、17秒以上で DNF です。区間計測は最大20フェーズ（途中の split は最大19個）です。split は単調増加し、最終タイムより小さい値のみを有効とします。

## 6. スクランブル生成
src/scramble.rs がパズルキーを tnoodle-rs のパズルレジストリへ接続します。3×3、3×3 OH、3×3 BLD、3×3 FMC には用途別の CubePuzzle 設定を選び、3×3 系には最低200msの探索時間を指定します。

一括生成・検証の上限は50件です。シード文字列は空文字を拒否し、128文字以内に制限します。スクランブル検証は単なる記号チェックではなく、TNoodle の描画／パーサー処理を通して実施します。

### vendored TNoodle
- crate 名: tnoodle-rs
- package version: 0.1.1
- upstream Rust port commit: e10065a5015b0bf0c8cbd691227e561b6f4d82cc
- official TNoodle reference release: v1.3.1
- official source update recorded in vendor/tnoodle-rs/UPSTREAM.md

Rust ポートは Java TNoodle の JDK 依存挙動を再現するため、乱数、HashMap、優先度キュー、数値変換などの互換層も持ちます。ただし Java 実装と完全に同一でない点も upstream README に明記されています。主な差は、Megaminx 描画順、identity hash に依存する順序、三角関数の丸め、Pyraminx / Skewb の乱数源などです。詳細は vendor/tnoodle-rs/README.md と UPSTREAM.md を参照してください。

ルートの tests/tnoodle_differential.rs は記録済み Java fixture と比較し、TNoodle の17 registry entry をカバーします。fixture 自体は tests/fixtures/puzzles.json にあります。

## 7. データモデルと保存
### 保存対象
- 試技: ID、時間、スクランブル、パズル、セッション、コメント、ペナルティ、日時、区間時刻
- 設定: 配色、背景画像、表示設定、インスペクション、振動、セッション、保存スクランブル、アルゴリズム、目標値

### IndexedDB
データベース名は sora-binary-storage、object store は records です。試技と設定を別キーで保存します。保存形式は Postcard のバイナリで、現在の compact format version は1です。

同じキーへの非同期書き込みは JavaScript ブリッジ内の Promise queue で直列化します。前の書き込みが失敗しても後続の書き込みを継続し、完了した古い Promise が後から追加されたキューを消さないようにしています。DB の open Promise が失敗した場合はキャッシュを解除して再試行可能にし、versionchange 時には接続を閉じます。

### スクランブル圧縮
compact_scramble.rs は一般的な回転記号を数値コードにし、よく使う手順を1トークン1バイトで表します。Square-1、Clock、独自記法など辞書にないトークンは、エスケープ記号・長さ・UTF-8 の形式で可逆保存します。これは一般的な圧縮アルゴリズムではなく、記法に合わせた辞書エンコードです。

### 旧データ移行
旧 LocalStorage にある JSON と Base64 化された Postcard を読み取り、IndexedDB へ移します。新規データの保存先は IndexedDB です。LocalStorage の Base64 デコーダーは互換移行のために残っています。

### バックアップ
JSON バックアップの version は1です。試技、セッション、選択中セッション・パズル、保存スクランブル、保存アルゴリズムを含みます。配色や背景画像などの全環境設定は含みません。

## 8. インポート／エクスポート
src/export.rs に形式ごとの変換・解析処理があります。
- Sora CSV は1つのセッション・1つのパズルの試技を扱います。
- csTimer JSON はセッション情報とパズル種別を読み取り、複数セッションとして取り込みます。
- Twisty Timer CSV はカテゴリとパズルでセッションをグループ化します。
- アルゴリズム CSV は復習履歴も対象にします。
- CSV 出力では表計算ソフトの数式として解釈される可能性のある先頭文字をエスケープします。

インポート前に件数やデータ構造を検査し、バックアップ復元時は ID 重複、参照先セッション、パズルキー、時間、split の順序を検証します。

## 9. 統計・練習
stats.rs は計測データを入力として平均、中央値、標準偏差、トリム平均、ローリング平均、PB 推移、TPS、時間分布、練習日数、区間統計、セッション比較を計算します。

training.rs は Again / Hard / Good / Easy による固定間隔スケジューリングを担当します。UI と保存状態は app.rs / preferences.rs が管理します。

## 10. スタイルとビルド
- HTML エントリ: index.html
- Trunk 設定: Trunk.toml
- スタイル: src/styles.css

CSS は単一ファイルです。Rust の画面実装と同様、画面構造が増えると変更範囲の把握が難しくなるため、CSS の責務を変更する場合は影響範囲を先に確認してください。

ローカル開発は trunk serve、リリースビルドは trunk build --release です。