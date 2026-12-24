# ブラウザー API リファレンス

## 1. 概要
sora はRust/WASM関数を `window.sora` に登録します。これは同じページ内のJavaScriptから利用するAPIであり、HTTP REST APIではありません。

`window.sora` はApp初期化時に作られます。IndexedDB初期ロードとWASMアプリ起動後に参照してください。

```js
console.log(window.sora.apiVersion);
console.log(window.sora.supportedPuzzles);
```

API versionは文字列 `"1"` です。Async関数を追加しましたが、既存の同期APIとの互換性を保つためversionは変更していません。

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

`supportedPuzzles` は各要素に `key`、`label`、`family` を持つ配列です。

## 3. スクランブル生成

### generateScrambles(puzzleKey, count)
同期互換APIです。

```js
const scrambles = window.sora.generateScrambles("333", 10);
```

- count: 1〜50
- 戻り値: JavaScript配列
- メインスレッド上で同期実行されるため、外部コードで大量生成する用途にはAsync版を推奨します。

### generateSeededScrambles(puzzleKey, seed, count)
同期互換のシード付き生成です。

```js
const scrambles = window.sora.generateSeededScrambles("333", "practice-001", 10);
```

- seed: 空文字不可、最大128文字
- count: 1〜50
- 同じパズルキー、シード、件数、ライブラリ実装を再利用する関数です。
- 同期実行のため、外部コードではAsync版を推奨します。

### generateScramblesAsync(puzzleKey, count)
Worker上で生成する非同期APIです。

```js
const scrambles = await window.sora.generateScramblesAsync("333", 10);
console.log(scrambles);
```

- 戻り値: Promise。解決値はスクランブル文字列の配列
- count: 1〜50
- Worker側でWASMを初期化して生成するため、メインスレッドを生成探索で占有しません。

### generateSeededScramblesAsync(puzzleKey, seed, count)
Worker上で実行するシード付き非同期APIです。

```js
const scrambles = await window.sora.generateSeededScramblesAsync(
  "333",
  "practice-001",
  10
);
```

- seed: 空文字不可、最大128文字
- count: 1〜50
- 戻り値: Promise。解決値はスクランブル文字列の配列

シード付き生成の再現性は、同じsora / tnoodle-rsバージョンと同じパズル設定を使うことが前提です。

## 4. スクランブル描画・検証

### drawScrambleSvg(puzzleKey, scramble)
```js
const svg = window.sora.drawScrambleSvg("333", "R U R' U'");
```

- 戻り値: SVG文字列
- 無効なパズルキーや手順では例外になります
- 同期関数です

SVGをDOMへ挿入する場合は、信頼できるsoraの生成結果のみを扱ってください。任意の外部入力をそのままinnerHTMLへ渡さないでください。

### validateScramble(puzzleKey, scramble)
```js
const valid = window.sora.validateScramble("333", "R U R' U'");
```

- 正常時はtrue
- 不正な手順では例外
- 最大文字数は4,096文字
- 同期関数です

### validateScrambles(puzzleKey, scrambles)
```js
const results = window.sora.validateScrambles("333", [
  "R U R'",
  "R X R",
  "F2 U2"
]);
```

- scrambles: 文字列配列
- 配列要素数: 1〜50
- 1要素あたり最大4,096文字
- 結果は入力順の配列
- 1要素の失敗が別要素の検証を止めることはありません
- 同期関数です

戻り値:
```js
[
  { valid: true, error: null },
  { valid: false, error: "2件目: ..." },
  { valid: true, error: null }
]
```

## 5. プロパティ
| property | 内容 |
|---|---|
| apiVersion | API version。現在は "1" |
| supportedPuzzles | 対応パズルのkey / label / family配列 |

## 6. エラー処理
同期APIは `try / catch`、Async APIは `try / catch` と `await` で処理します。

API内部で発生した同期処理・非同期Worker処理のエラーは、ブラウザーの開発者ツール Console に `[sora API]` の接頭辞付きで `console.error` 出力されます。Promiseのrejectも呼び出し元へ返されるため、呼び出し元でも捕捉してください。

```js
try {
  const scrambles = await window.sora.generateScramblesAsync("333", 10);
  console.log(scrambles);
} catch (error) {
  console.error("sora API error:", error);
}
```

非同期生成ではWorkerの初期化、メッセージ処理、WASM生成処理の失敗がPromiseのrejectとして返ります。

## 7. 実装上の注意
- APIはアプリ本体のWASM初期化後に利用できます。
- 外部コードからの生成にはWorker経由のAsync版を推奨します。
- 既存同期生成API、描画、検証はメインスレッドで実行されます。
- 生成・検証のバッチ上限は50件です。
- APIはページ内で利用するもので、別端末からHTTP経由で呼び出すエンドポイントはありません。
