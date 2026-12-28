# アーキテクチャ

## 1. 全体像
sora は Rust + WebAssembly を中心にしたクライアントサイド Web アプリケーションです。Leptos CSR がDOMとリアクティブ状態を構築し、試技・設定は利用ブラウザーの IndexedDB に保存します。サーバーAPI、アカウント、クラウド同期はありません。

```text
src/main.rs
  ├─ storage::load_initial_data()
  └─ Leptos mount_to_body()
       └─ app::App()
            ├─ timer / history / sessions / stats / settings
            ├─ api::install_global_api() ── window.sora
            └─ scramble_worker ── Web Worker + worker-side WASM
```

初期データの読み込み完了後に Leptos をマウントします。

## 2. 技術スタック
| 領域 | 技術 |
|---|---|
| 言語 | Rust 2021 |
| UI | Leptos 0.8 CSR |
| 実行環境 | wasm32-unknown-unknown |
| Rust / JS境界 | wasm-bindgen、js-sys、web-sys |
| シリアライズ | Serde、serde_json、Postcard |
| スクランブル | vendored tnoodle-rs 0.1.1 |
| 保存 | IndexedDB |
| Worker | Web Worker module |
| 開発・ビルド | Cargo、Trunk |
| テスト | Rust unit tests、TNoodle fixture 比較 |

IndexedDBのPromise、トランザクション、同一キー書き込みキューは `src/storage.rs` 内のinline JavaScriptブリッジで扱います。スクランブルWorkerの起動とメッセージ受け渡しもwasm-bindgenのinline JavaScriptを利用します。

## 3. Rustモジュール
| ファイル | 責務 |
|---|---|
| src/main.rs | panic hook、初期データロード、Leptosマウント |
| src/lib.rs | モジュール公開とWASM専用モジュール |
| src/app.rs | Appの状態、画面、Leptosイベント、ページ構築 |
| src/app/keyboard.rs | 入力・操作要素上でタイマーのグローバルショートカットを抑止 |
| src/app/layout.rs | タイマー画面と配置プレビューの要素位置スタイル |
| src/app/navigation.rs | モバイルナビゲーションのアイコン・ポインター判定 |
| src/app/helpers.rs | App内で共有するページ型、日付・時刻・表示補助 |
| src/app/solve_actions.rs | 履歴追加・編集・削除、タイマー開始、区間計測、保存呼び出し |
| src/models.rs | Solve、Penalty、Session、バックアップ構造、履歴検証 |
| src/preferences.rs | 設定、RGBバックアップ変換、旧配色移行、保存検証 |
| src/timer.rs | 経過時間、更新間隔、時刻書式、インスペクション |
| src/scramble.rs | パズル一覧、TNoodle呼び出し、検証、SVG |
| src/scramble_worker.rs | Workerへの要求、Promise待機、結果の型変換 |
| public/scramble-worker.js | Worker側WASM初期化、スクランブル生成、応答 |
| src/compact_scramble.rs | スクランブル文字列の可逆エンコード |
| src/storage.rs | IndexedDB、Postcard、旧形式移行、非同期保存・削除・容量測定 |
| src/storage/legacy_preferences.rs | 旧PreferencesのPostcard構造を判別し、現行設定へ変換 |
| src/stats.rs | 平均、ローリング平均、PB、TPS、活動日数、区間統計 |
| src/training.rs | 復習間隔、XP、レベル、練習時間 |
| src/export.rs | JSONバックアップ、CSV、csTimer / Twisty Timer解析 |
| src/api.rs | wasm-bindgen公開関数、window.sora登録 |

画面本体はまだ `src/app.rs` に大きく残っています。共通補助関数、履歴操作、キーボード判定、配置スタイル、ナビゲーションを別モジュールへ移しました。画面単位のコンポーネント分割とセッション／インポート処理の独立化は、動作を確認しながら段階的に進めます。

## 4. 起動とリアクティブ状態
1. `main.rs` がpanic hookを設定します。
2. `storage::load_initial_data()` が試技と設定を並列ロードします。
3. Leptosが `App` をマウントします。
4. `api::install_global_api()` が `window.sora` を登録します。
5. Appが試技、設定、タイマー状態、ページなどをsignalで保持します。

画面遷移はURLルーティングではなく、Page enumの状態切り替えです。

## 5. タイマー更新
計測開始時に `performance.now()` を保存し、表示更新時・停止時に差を求めます。

```text
elapsed_ms = performance.now() - started_at
```

経過時間をtickごとに加算する方式ではありません。表示更新には再帰的な `setTimeout` を使い、Running / Inspection は16ms、Idle / Armed / Stopped は250ms間隔で更新します。実計測は単調時計の差から求めるため、表示更新間隔を落としても計時値に遅延が足されることはありません。

試技の保存日時には `Date.now()` を使い、計測用時計とカレンダー上の日時を分けています。

## 6. スクランブルWorker
`src/scramble_worker.rs` がmodule Workerを起動し、`public/scramble-worker.js` がWorker側でWASMを初期化します。

- メイン画面の初期スクランブル生成
- 次のスクランブル
- パズル切り替え後の生成
- 一括生成とシード付き一括生成
- バックアップ／履歴インポート後の次スクランブル生成

これらはWorker経由で実行し、探索処理でメインスレッドを占有しないようにしています。Workerへの要求はIDで対応付けられ、結果・エラーをPromiseで返します。Worker側のWASMはメインアプリとは別に初期化されます。

既存互換性のため `window.sora.generateScrambles` と `generateSeededScrambles` は同期関数のまま残しています。新しい `generateScramblesAsync` / `generateSeededScramblesAsync` はWorker経由です。外部JavaScriptでは非同期版を推奨します。

### vendored TNoodle
- crate: tnoodle-rs 0.1.1
- upstream Rust port commit: e10065a5015b0bf0c8cbd691227e561b6f4d82cc
- official TNoodle reference release: v1.3.1

RustポートにはJava版と完全一致しない内部挙動があり、その差異は `vendor/tnoodle-rs/README.md` と `UPSTREAM.md` に記載されています。 `tests/tnoodle_differential.rs` は記録済みfixtureと比較し、17個のregistry entryをカバーします。

## 7. データモデルとIndexedDB
データベース名は `sora-binary-storage`、object storeは `records` です。試技履歴とPreferencesは別キーに保存します。

- 試技は100件単位の `CompactSolveChunk` としてPostcard化し、チャンク数を別キーで管理
- 設定はバージョン2の `CompactPreferences` としてPostcard化
- 旧Preferencesの複数のフィールド配置・型に対応するデコーダーを用意し、新形式の保存成功後に旧IndexedDBキーを整理
- スクランブル文字列は独自の可逆辞書エンコード
- 同じキーへの非同期書き込みはPromise queueで直列化
- 書き込みの成否はPromise完了後にRustへ返す
- 履歴削除は試技キーだけを削除
- 全削除は保存キューの完了を待ってからobject storeをclear
- 容量情報は試技チャンク・設定・旧形式データの概算バイト数と、ブラウザーが報告するオリジン保存枠を別々に表示

旧LocalStorageのJSON／Base64 Postcardは移行用に読み取ります。新規保存はIndexedDBのみです。

試技履歴は100件単位のPostcardチャンクとして保存します。チャンク群と件数メタデータはIndexedDBの同一トランザクションで更新されるため、途中までのチャンクだけが新しい状態になることを防ぎます。現在の保存APIは変更後の履歴全体を受け取るため、チャンク化してもRust側で全履歴を再分割・シリアライズする処理は残ります。

## 8. JSONバックアップ
JSONバックアップはバージョン2で出力します。対象は試技、セッション、選択中パズル・セッション、保存スクランブル、保存アルゴリズム、非画像設定です。

配色は数値RGBオブジェクトで表現します。インスペクション、振動、表示設定、目標値なども含みます。背景画像データは含めません。復元時に現在のローカル背景画像を保持します。旧バージョン1のバックアップも復元可能です。

## 9. 統計・アルゴリズム練習
`stats.rs` は平均、中央値、標準偏差、トリム平均、ローリング平均、PB推移、TPS、時間分布、活動日数、区間統計を計算します。

`training.rs` はAgain / Hard / Good / Easyの固定式復習間隔に加え、評価カウンターからXPを算出します。Again 2、Hard 8、Good 15、Easy 20 XPで、100 XPごとにレベルが上がります。アルゴリズムごとの連続成功数、5回以上の習得認定、練習回数・時間も既存の保存フィールドで管理します。

## 10. 開発
- HTML entry: `index.html`
- Trunk設定: `Trunk.toml`
- CSS: `src/styles.css`

```sh
trunk serve
trunk build --release
```
