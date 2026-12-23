# sora アーキテクチャ

## Rust を中心とした構成

| 領域 | 実装 |
|---|---|
| UI とリアクティブ状態 | Rust / Leptos 0.8 CSR |
| タイマー状態機械 | Rust |
| 経過時間 | Rust からブラウザーの \`performance.now()\` を参照 |
| スクランブル生成 | Rust / tnoodle-rs |
| 乱数 | TNoodle互換SHA1PRNGとOS/Web Crypto由来の乱数 |
| 統計・ペナルティ | Rust |
| 履歴・設定保存 | Rust から LocalStorage |
| API | WebAssembly に公開する Rust 関数 |

アプリケーションの機能ロジックを JavaScript で実装しません。Trunk が生成する JavaScript は WebAssembly のロードに使用する補助コードです。

## タイマー精度

表示更新用の間隔タイマーは16msです。経過時間を加算し続ける方式ではなく、各回で \`performance.now() - started_at\` を再計算します。描画やブラウザーのスケジューリング遅延があっても、計測値に累積誤差が入りにくい構成です。

## スクランブル生成と互換性

soraはRustポートの \`tnoodle-rs 0.1.1\` を使用します。生成にはライブラリの \`generate_scrambles()\` を利用し、TNoodleと同じSHA1PRNGベースの安全な乱数経路を使います。3×3系の生成ではTNoodleの探索時間に合わせ、最低200msの探索時間を指定します。

ただし、WCAの公式プログラムTNoodle-WCA 1.3.1は2026年12月20日に公開され、ARM上の丸め処理修正を含みます。Rustポート0.1.1の公開日は2026年10月7日です。現段階では公式1.3.1の全差分について移植・照合テストが完了していないため、全イベントの完全一致を保証しません。今後、公式タグとの差分、各パズルの出力、乱数、数値処理を段階的に検証します。競技会の公式スクランブル生成には、WCAが指定する最新の公式TNoodleを使用してください。

## バッチ生成API

\`sora_generate_scrambles(puzzle_key, count)\` をWebAssemblyの公開関数として提供します。生成数は1〜50に制限し、JSON配列文字列を返します。現段階ではブラウザー内で呼び出すWASM APIです。外部サービスからHTTPで呼び出せる公開REST APIには、別途サーバーの配置先とURLが必要です。

## 保存

Solve履歴と設定はLocalStorageに保存します。画像は選択されたファイルをData URLとして保存するため、大きな画像を設定するとブラウザーの保存容量に達する可能性があります。軽量な画像を推奨します。

## ライセンス

TNoodle由来のスクランブルライブラリはGPL-3.0-or-laterです。soraのライセンス情報もこれに合わせています。
