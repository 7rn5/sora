# sora アーキテクチャ

## Rust を中心とした構成

| 領域 | 実装 |
|---|---|
| UI とリアクティブ状態 | Rust / Leptos 0.8 CSR |
| タイマー状態機械 | Rust |
| 経過時間 | Rust からブラウザーの \`performance.now()\` を参照 |
| スクランブル生成 | Rust / tnoodle-rs |
| 乱数シード | ブラウザーの Web Crypto |
| 統計・ペナルティ | Rust |
| 履歴・設定保存 | Rust から LocalStorage |
| API | WebAssembly に公開する Rust 関数 |

アプリケーションの機能ロジックを JavaScript で実装しません。Trunk が生成する JavaScript は WebAssembly のロードに使用する補助コードです。

## タイマー精度

表示更新用の間隔タイマーは16msです。経過時間を加算し続ける方式ではなく、各回で \`performance.now() - started_at\` を再計算します。描画やブラウザーのスケジューリング遅延があっても、計測値に累積誤差が入りにくい構成です。

## スクランブル生成

スクランブル生成はRust版TNoodleライブラリ \`tnoodle-rs 0.1.1\` を使用します。同じJava互換乱数シードに対してJava版TNoodleと一致する出力を目指す移植で、ライブラリ側は差分フィクスチャテストを公開しています。

ただしWCAが2026年12月20日に公開したTNoodle-WCA 1.3.1と、Rustポートのリリース日（2026年10月7日）は異なります。1.3.1の変更内容にはARM上の丸め誤差修正が含まれるため、現在のRust依存だけで「1.3.1と全イベントで完全一致」とは断言しません。次の開発段階で公式タグとの差分を照合し、必要な変更をRust側へ移植します。

## バッチ生成API

\`sora_generate_scrambles(puzzle_key, count)\` をWebAssemblyの公開関数として提供します。生成数は1〜50に制限し、JSON配列文字列を返します。現段階ではブラウザー内で呼び出すWASM APIです。外部サービスからHTTPで呼び出せる公開REST APIには、別途サーバーの配置先とURLが必要です。

## 保存

Solve履歴と設定はLocalStorageに保存します。画像は選択されたファイルをData URLとして保存するため、大きな画像を設定するとブラウザーの保存容量に達する可能性があります。軽量な画像を推奨します。

## ライセンス

TNoodle由来のスクランブルライブラリはGPL-3.0-or-laterです。soraのライセンス情報もこれに合わせています。
