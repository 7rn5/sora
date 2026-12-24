# ブラウザー API リファレンス

## 1. 概要
sora は Rust/WASM の関数を window.sora に登録します。これは同じページ内の JavaScript から呼び出すための API です。HTTP REST API ではありません。

window.sora は App の初期化時に作られます。起動時には IndexedDB の初期ロードが先に実行されるため、利用コードは WASM アプリの起動後に API を参照してください。

```js
console.log(window.sora.apiVersion);
console.log(window.sora.supportedPuzzles);
```

現在の API version は文字列 "1" です。

## 2. パズルキー
| key | label |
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

supportedPuzzles は各要素に key、label、family を持つ配列です。

## 3. 関数
### generateScrambles(puzzleKey, count)
```js
const scrambles = window.sora.generateScrambles('333', 10);
console.log(scrambles);
```
指定したパズルのスクランブルを生成します。
- puzzleKey: 上記一覧のキー
- count: 1〜50
- 戻り値: スクランブル文字列の JavaScript 配列

### generateSeededScrambles(puzzleKey, seed, count)
```js
const scrambles = window.sora.generateSeededScrambles(
  '333',
  'practice-001',
  10
);
```
シードを指定した一括生成です。
- seed: 空文字不可、最大128文字
- count: 1〜50
- 同じパズルキー、シード、件数、ライブラリ実装を使って生成条件を再利用するための関数です。
- 戻り値: スクランブル文字列の JavaScript 配列

シード付き生成の再現性は、同じ sora / tnoodle-rs バージョンと同じパズル設定を使うことを前提にしてください。ライブラリ更新時は fixture と互換性テストを確認してください。

### drawScrambleSvg(puzzleKey, scramble)
```js
const svg = window.sora.drawScrambleSvg('333', "R U R' U'");
```
スクランブルをパズル SVG に描画します。
- scramble: 有効な手順である必要があります。
- 戻り値: SVG の文字列
- 無効なパズルキーや手順では例外になります。

SVG を DOM に挿入する場合は、信頼できる sora の生成結果のみを扱ってください。任意の外部入力をそのまま innerHTML に渡さないでください。

### validateScramble(puzzleKey, scramble)
```js
const valid = window.sora.validateScramble('333', "R U R' U'");
```
1件のスクランブルを検証します。
- 正常時の戻り値: true
- 不正な手順: エラー文字列を含む JavaScript 例外
- 最大文字数: 4,096文字

この検証は TNoodle のスクランブル描画／解析処理を利用します。

### validateScrambles(puzzleKey, scrambles)
```js
const results = window.sora.validateScrambles('333', [
  "R U R'",
  'R X R',
  'F2 U2'
]);

console.log(results);
```
複数の手順を独立して検証します。
- scrambles: 文字列の JavaScript 配列
- 配列要素数: 1〜50
- 1要素あたり最大4,096文字
- 配列自体が不正、件数超過、文字列以外の要素がある場合は例外
- 各要素の検証結果は入力順に返します

戻り値の形式:
```js
[
  { valid: true, error: null },
  { valid: false, error: '2件目: ...' },
  { valid: true, error: null }
]
```
1件の手順が不正でも、ほかの要素の検証は続行します。各エラーには1始まりの要素番号が含まれます。

## 4. 利用可能なプロパティ
| property | 内容 |
|---|---|
| apiVersion | API version。現在は "1" |
| supportedPuzzles | 対応パズルの key / label / family 配列 |

## 5. エラー処理
各関数は、不正なパズルキー、件数、シード、スクランブルなどで例外を投げる場合があります。呼び出し側で try / catch を使用してください。

```js
try {
  const scrambles = window.sora.generateScrambles('333', 10);
  console.log(scrambles);
} catch (error) {
  console.error('sora API error:', error);
}
```

## 6. 実装上の注意
- API はアプリ本体の WASM 初期化後に利用できます。
- API 呼び出しは現状同期実行です。大量生成や重いパズルではメインスレッドを占有する可能性があります。
- 生成・検証のバッチ上限は50件です。
- ブラウザー内 API であり、別端末から HTTP で呼び出すためのエンドポイントは提供しません。
- すべての生成・検証ロジックは Rust/WASM と vendored TNoodle Rust ポート側で実行します。