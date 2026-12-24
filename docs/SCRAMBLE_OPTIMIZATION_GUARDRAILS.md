# スクランブル生成の正当性ガードレールと最適化方針

> 調査基準: `main` / 2026-12-25（今回の最適化反映後）  
> 調査日: 2026-12-25  
> 対象: `src/scramble.rs`、Web Worker、vendored `tnoodle-rs`、各パズルの生成器・探索器、既存の差分テスト  
> 目的: WCA規則と既存TNoodle互換性を守りながら、性能改善のために変更してよい実装と、挙動を変える前に必ず根拠を確認すべき処理を区別する。

---

## 1. 最重要の前提

### 1.1 大会用の公式スクランブルと、soraの練習用生成は別物

WCA規則 4b は、大会で使用するスクランブル列を、現行の公式WCAスクランブルプログラムで生成することを要求している。2026-12-25時点でWCAが案内している公式プログラムは **TNoodle-WCA-1.3.1** である。

soraはJava版TNoodleを参考にしたRustポート `tnoodle-rs` を同梱しているが、**それだけでsoraの出力が大会用の公式スクランブルとして認められるわけではない**。soraの生成機能は練習・個人利用向けとして扱い、大会用スクランブルの公式性をうたわないこと。

参照:
- [WCA Regulations](https://www.worldcubeassociation.org/regulations.html) — Article 4b、4b3、4d
- [WCA Scrambles](https://www.worldcubeassociation.org/regulations/scrambles) — 現行の公式スクランブルプログラム
- [TNoodle-WCA 1.3.1](https://github.com/thewca/tnoodle/releases/tag/v1.3.1)

### 1.2 WCAが定めるのは出力の正当性であり、Rust内部の実装方法ではない

WCA規則は、使用する公式プログラム、スクランブルが作る状態の分布、最小距離、特定種目の例外などを定めている。Rustでのデータ構造、メモリ確保の方法、探索器の保持方法、Workerでの実行方法まで指定しているわけではない。

したがって、次のように判断する。

- **変更してよいもの:** 同じ状態分布・合法性・出力上の意味を保つ、メモリ確保削減、バッファ再利用、探索器再利用、テーブルの先行初期化、不要なコピー削減、計測コード。
- **慎重に扱うもの:** 乱数の消費順、乱数源、状態サンプリング、候補の探索順、枝刈り条件、最小距離判定、ランダムターン数、手順の正規化、向きの選択。
- **変更禁止という意味ではない:** 後者も必要なら改善できる。ただし、WCA条件・既存互換性・正当性への影響を説明でき、適切なテストで裏付けられる場合に限る。

「元のソースだから触らない」ではなく、**「意味を変えずに速くできるなら積極的に変える。意味が変わる可能性があるなら先に証明する」**を基本方針とする。

---

## 2. WCA規則と照らし合わせた必須条件

WCA Regulations 2026-04-01版のArticle 4b3は、原則として、解くのに少なくとも2手必要な合法状態全体から等確率で状態を選ぶことを求める。種目ごとの例外として、次の条件が示されている。

| 種目・条件 | WCA側の条件 | 最適化時に守ること |
|---|---|---|
| 通常のランダム状態スクランブル | 対象となる合法状態の等確率性。少なくとも2手の距離 | 状態サンプリングの偏りを導入しない。最小距離判定を省略しない |
| 2×2 | 少なくとも4手の距離 | 2×2用の状態生成・距離条件を維持 |
| Skewb | 少なくとも7手の距離 | Skewb専用の距離判定・生成経路を維持 |
| Square-1 | 少なくとも11手の距離。直前に `(X,Y)` を行わなくても `/` が可能な状態 | 距離だけでなくslashability条件も維持 |
| Pyraminx | 少なくとも6手の距離 | Pyraminx専用の距離条件を維持 |
| 5×5、6×6、7×7、Megaminx | ランダム状態方式ではなく、十分な数のランダムムーブを使用 | 生成ムーブ数や非冗長化を性能だけを理由に減らさない |
| BLD種目 | Article 4b3aに従いランダムな向きも等確率で扱う | 向きの候補集合・選択確率・適用順を維持 |

この表はWCA規則の条件を開発時に見落とさないための要約であり、規則本文の代替ではない。特に「十分な数のランダムムーブ」は、実装の回転数を自由に減らしてよいという意味ではない。TNoodleの既存実装・大会用公式プログラムとの互換性を含めて判断すること。

### 2.1 偏りを招くため避けるべき最適化

次の方法は、生成時間を短くできても状態分布を変えたり、特定の結果を選別したりする可能性がある。正当性の証明なしに導入しない。

- 生成に時間がかかった状態だけを捨てて再生成する。
- 特定のスクランブル長、見た目、解法の短さ、探索時間を条件に結果を選ぶ。
- 乱数の代わりに時刻・カウンター・固定値を使う。
- 乱数の範囲や候補集合を狭める、候補の一部を常に優先する。
- 連続ムーブ数を単純に減らす、または必要な距離判定・検証を省略する。
- 探索の候補上限・枝刈り・終了条件を性能目標だけで緩める。

特に時間に基づく拒否・再試行は、探索時間と状態の性質に相関があれば分布を歪めるおそれがある。高速化は、サンプリング後の状態を選別する方向ではなく、同じサンプリングと検証をより効率よく実行する方向を優先する。

### 2.2 規則上の「向き」と描画上の「向き」を混同しない

Article 4b3aのBLD向けランダム向きと、Article 4dの種目ごとの開始時の色・面の向きは別の話である。前者は生成するスクランブル状態／向きの分布、後者は競技者がキューブを持つときの規則である。

`draw_scramble`、色スキーム、面ラベル、手順の向き・回転表現を変更する場合、生成された状態が変わっていないかだけでなく、表示された図が同じ状態を正しく表すかも確認する。

### 2.3 Square-1は通常の手数カウントに置き換えない

Square-1ではWCA 12c4に関係する手数の扱いがある。現在の `SquareOneState::move_cost` は、`(X,Y)` のターンも `/` もそれぞれ1手として扱う。また、状態によっては直ちに `/` を行えず、直前のターンとの関係を含めてslashabilityを評価する処理がある。

この処理を通常の文字列トークン数や回転量合計に置き換えると、WCAの距離条件を誤判定する可能性がある。

---

## 3. 17パズルの実装経路と保護すべき挙動

アプリ側の一覧は `src/scramble.rs::PUZZLES`。17項目の内訳は、WCA種目用のパズルに加えてFTOを含む。FTOはこのアプリの追加パズルとして扱い、WCA公式種目・公式スクランブルと混同しない。

また、vendored側の `PuzzleRegistry::ALL` は別の17項目で、内部用の非公式 `444fast` を含み、アプリ側の `333oh` は独立したregistry variantではなく通常の3×3生成経路を共有する。**アプリ一覧とvendored registryの17項目は一対一で同じ集合ではない。**

| アプリのキー | 現在の生成方式 | 挙動を変える前に確認する条件 |
|---|---|---|
| `222` | ランダム状態を選び、2×2専用solverでスクランブル化 | 合法状態のサンプリング、少なくとも4手の距離、solverが作る状態との一致 |
| `333` | min2phaseでランダム3×3状態を解く | 置換・向き・パリティを含む合法状態分布、最小距離判定、solver出力の適用後状態 |
| `333oh` | `333` と同じCubePuzzle 3×3経路 | `333` と同じ状態分布を維持。OH用に独自の分布を作らない |
| `444` | threephaseでランダム4×4状態を解く | 4×4合法状態・探索候補・3フェーズの完了条件、最終3×3縮約解 |
| `555` | ランダムターン | TNoodleのムーブ集合・ムーブ数・連続ムーブの冗長性処理 |
| `666` | ランダムターン | 同上 |
| `777` | ランダムターン | 同上 |
| `pyram` | Pyraminxランダム状態 + 専用solver | 最小距離6、現行の11手生成制約、tip処理、状態サンプリング |
| `skewb` | Skewbランダム状態 + 専用solver | 最小距離7、現行の11手生成制約、状態サンプリング |
| `minx` | 7行×11手相当のMegaminxランダムターン手順 | WCAのランダムムーブ方式、行数・R/D/Uの構成・方向選択 |
| `clock` | ダイヤル値とピン列をランダム化する専用生成 | ダイヤル値範囲、前後面、`y2`、ピン／手順の意味 |
| `sq1` | Square-1ランダム状態 + sq12phase | 最小距離11、slashability、WCA 12c4のmove cost、合法な `/` |
| `fto` | FTOランダム状態 + fto3phase | FTOの合法状態制約、solverの自己検証、手順を適用した状態との一致。WCA公式種目として扱わない |
| `333ni` | 3×3ランダム状態 + ランダム向き | BLD向けの向きの等確率性、最初の手の軸制約、向き適用時の手順整理 |
| `333fm` | ランダム3×3状態にTom2形式のprefix/suffixを追加 | prefix/suffix、端の軸制約、相殺防止、最終状態の分布を維持 |
| `444ni` | 4×4ランダム状態 + ランダム向き | 4×4の状態分布に加えてBLD向け向きの等確率性 |
| `555ni` | 5×5ランダムターン + ランダム向き | ランダムターン条件に加えてBLD向け向きの等確率性 |

以下は現行ソースで確認した重要な値である。変更には理由と根拠が必要。

- 2×2の最小距離は4。専用solverはランダム状態から11手の生成手順を構成する。
- 3×3 solverは最大深さ21、タイムアウト60,000msで呼び出されている。現行の `min_search_time` は `Duration::ZERO`。
- 5×5〜7×7の `DEFAULT_LENGTHS` はそれぞれ60、80、100。
- Megaminxの `random_move_count` は77（11×7）で、専用の7行形式を生成する。
- Pyraminxは最小距離6、Skewbは最小距離7。各専用生成器は現行ソースで11手の生成を指定している。
- Square-1の最小距離は11。slashabilityを考慮する独自処理がある。
- 4×4と4×4 BLDは同じthreephase系solverを使用し、BLD側はその後にランダム向きを適用する。

この値は現行ソースのスナップショットであり、WCA規則本文そのものに固定値が書かれているとは限らない。将来TNoodleやWCA規則を更新するときは、現行値を機械的に維持するのではなく、公式ソースと照合して更新する。

---

## 4. 変更に特に慎重であるべきファイル・処理

ここでいう「慎重」は変更禁止ではない。**生成結果の意味や公開契約に直接関わるため、最適化のたびに影響確認が必要**という意味である。

### 4.1 アプリのパズル識別・振り分け

**ファイル:** `src/scramble.rs`

重要な処理:
- `PUZZLES` と各 `key`
- `generate_from_official_puzzle`
- `generate_seeded_many`
- `draw_svg`
- `validate_scramble` / `validate_many`

理由:
- パズルキーは画面の選択状態、保存済みセッション、Workerキュー、生成ルートの識別子として使われる。
- `333oh` は `333` と同じ共有Registryインスタンスへ解決する。`333ni` と `333fm` はそれぞれ専用のRegistry variantを使う。
- ここで別のvariantに振り分けると、同じキーでも別の分布・表記・解法になる可能性がある。
- 検証とSVG描画は、生成器とは別の経路だが、合法手順や盤面の意味を保証するうえで重要。

安全な改善候補:
- 不必要な文字列確保や重複変換の削減。
- key検索の小さな効率改善。ただし保存データ・Worker・外部APIのキー互換性は維持。
- 生成処理と描画・検証処理の計測を分ける。

### 4.2 TNoodleの共通生成ルール

**ファイル:** `vendor/tnoodle-rs/src/scrambles/puzzle.rs`

特に重要:
- `PuzzleState` / `Puzzle` trait
- `Puzzle::generate_wca_scramble`
- `Puzzle::generate_random_moves`
- `generate_random_turns`
- `move_cost`、`solve_in`、`uses_generic_solver`

理由:
- 共通のランダムターン生成、最小距離チェック、解ける状態の判定、ムーブコストが集まっている。
- TNoodle-WCA 1.3.1では、最小距離が2を超えるパズルを汎用fringe solverに流さないガードが入っている。専用solverを持つパズルの経路と汎用solverの経路を混同しない。
- `generate_random_turns` は単にランダム文字を並べる処理ではない。パズルのsuccessor集合、Java互換の順序、冗長手の回避、AlgorithmBuilderによる状態更新を含む。

最適化は可能だが、候補集合、順序、乱数消費、move cost、距離チェックを変えた場合は、正当性とTNoodle互換性を個別に証明すること。

### 4.3 パズルregistryとキー対応

**ファイル:** `vendor/tnoodle-rs/src/scrambles/registry.rs`

重要な処理:
- `PuzzleRegistry::ALL`
- `from_key`
- `scrambler`
- 各 `LazyLock<Scrambler>`

理由:
- registryはパズル種別と生成器を結び付ける中心。
- registryの内部17項目には非公式 `444fast` があり、アプリの17項目と完全一致しない。
- `LazyLock` による共有インスタンス化は、各Puzzleが持つ探索器やテーブルの生存期間にも影響する。

最適化する場合も、keyの安定性、内部variantの区別、インスタンス共有のライフサイクルを維持する。

### 4.4 Cubeの状態生成・variant分岐

**ファイル:** `vendor/tnoodle-rs/src/puzzle/cube.rs`

重要な処理:
- `CubeVariant`
- `CubePuzzle::with_variant`
- `three_random_moves` / `four_random_moves`
- `random_orientation`
- `apply_orientation` / `append_orientation`
- `Puzzle for CubePuzzle::generate_random_moves`

理由:
- 2×2・3×3・4×4・ランダムターン系・BLD・FMCの異なる方式がここで分岐する。
- 3×3の `random_cube` は置換・向き・パリティを扱う。4×4のthreephase、2×2の専用solver、5×5〜7×7のランダムターンは同じ方法ではない。
- BLDの向き、FMCのprefix/suffix、最初／最後の軸制約を外すと、出力の意味や互換性が変わる。
- `TNOODLE_333_MIN_DISTANCE` による最小距離上書きがある。固定値と決めつけない。

現行CubePuzzleは `three_searchers: PerThread<SearchWca>` と `four_searchers: PerThread<threephase::Search>` を持つ。アプリ側も `PuzzleRegistry::scrambler()` が返す `LazyLock` の共有インスタンスを使用するようになり、3×3/3×3 OH/3×3 BLD/3×3 FMCをバッチ間で同じPuzzleインスタンスに結び付ける。これにより、3×3探索器のスレッド単位再利用がバッチをまたいで機能する。4×4も同じくRegistryの共有インスタンスを使用する。

### 4.5 専用パズルsolver

**主なファイル:**
- `vendor/tnoodle-rs/src/puzzle/two_by_two_solver.rs`
- `vendor/tnoodle-rs/src/puzzle/pyraminx_solver.rs`
- `vendor/tnoodle-rs/src/puzzle/skewb_solver.rs`
- `vendor/tnoodle-rs/src/puzzle/square_one.rs`
- `vendor/tnoodle-rs/src/sq12phase/search.rs`
- `vendor/tnoodle-rs/src/fto3phase/search.rs` / `cubie.rs` / `coord.rs`

理由:
- solverの探索条件・座標化・枝刈りは、出力が正しい状態を生成できるかに直結する。
- 探索上限を変えると、解が見つからなくなる、必要な候補を見落とす、解法の分布や出力が変わる可能性がある。
- Square-1やFTOのような専用solverを汎用ランダムターン方式に差し替えない。

安全な改善候補:
- Solverインスタンスの適切な再利用。
- 一時Vec/Stringの容量再利用、固定長配列化。
- テーブル初期化と本検索の分離。
- 探索中に意味を持たないコピー・再計算の削減。
- ただし、探索順・枝刈り・候補の採否は変更前後の同一性を検証する。

### 4.6 乱数・Java互換レイヤー

**主な範囲:** `vendor/tnoodle-rs/src/java/`、`vendor/tnoodle-rs/src/puzzle/search_random.rs`

理由:
- Java版TNoodleとの互換には、SHA1PRNG、Java Random、乱数範囲の選び方、ハッシュ順などが関係する。
- 同じseedで同じ出力を得る性質を使うfixtureテストがある。
- Pyraminx / Skewbは、状態サンプリングに使う乱数と、同じ長さの解の選択に使う `SearchRandom` が別に存在する。現行デフォルトは後者にOS entropyを使う。したがって、これらを含む全パズルで「同じseedなら必ず同じ文字列になる」と決めつけない。

乱数生成器、seed処理、候補順序を変える場合は、性能改善だけでなく再現性と出力分布の影響を検証する。

### 4.7 Worker・初期化・メインスレッド分離

**ファイル:**
- `src/main.rs`
- `src/scramble_worker.rs`
- `public/scramble-worker-bootstrap.js`

理由:
- WorkerはWASMを独立して読み込み、初期化し、リクエストIDで応答を対応付ける。
- Workerエラー時のPromise拒否、Workerの終了・再生成、初期化済みパズルの追跡は、生成結果だけでなくアプリの停止・固まりやすさに関わる。
- タイマー操作中に重い探索をメインスレッドへ移さない。
- 先行生成キューはパズルkeyごとに管理され、最大3件を保持する。keyを変える場合はキュー分離も維持する。
- 選択中パズルのテーブルはWorker内で先行初期化する。対象は2×2、3×3系、4×4系、Pyraminx、Skewb、Square-1、FTO。
- Worker要求には180秒のタイムアウトがあり、期限超過時は該当Workerを終了して保留中要求を拒否し、次回要求でWorkerを再生成する。タイムアウト時は同期メインスレッド生成へフォールバックしない。

**性能計測の主指標:** コンソールの `[sora Scramble][INFO] 先行生成完了` に出る `elapsed_ms`。これはWorker要求から応答、キューへの格納までの時間を含む。キューから1件取り出す時間は、既に生成済みの結果を消費するだけなので、先行生成性能の主指標にしない。

### 4.8 ビルド設定・依存関係

**ファイル:** `Cargo.toml`、`vendor/tnoodle-rs/Cargo.toml`、`Trunk.toml`

これらは実行環境や生成されるWASMの前提を決める。CPUコード内の最適化とは別の変更として扱う。

現状の設定にはrelease時の `lto = true`、`codegen-units = 1`、`opt-level = "z"`、`panic = "abort"`、vendored側のdefault `parallel` feature（Rayon）がある。**プロファイル・target・feature・依存関係・WASMコンパイルフラグは、明示的な許可と別途の検証なしに変更しない。** SIMD128やWASM threadingを、ビルド設定を変えずに使用できると推測して実装しない。

---

## 5. 積極的に最適化してよい領域

以下は、規則と出力の意味を保てる限り、積極的に改善してよい。

### 5.1 メモリ確保とデータ移動

- ループ内で毎回生成される一時Vec/Stringを再利用する。
- 長さが固定のデータは、範囲と上限が明確なら固定長配列を検討する。
- 同じ文字列・状態表現の不要な複製を削減する。
- `String::clone`、`to_owned`、中間Vecを、意味を変えずに減らす。
- `generate_random_turns` は候補選択時に文字列を毎回複製しない。Cubeの静的ムーブ名は `Cow<'static, str>` で借用し、動的なムーブ名は既存どおり所有する。
- 候補選択は従来どおりJava互換のreservoir samplingを使い、候補列・乱数呼び出し順・冗長候補の除去規則を維持する。
- ただし、切り詰める文字列の前後空白の意味を変えない。`trim()` と `trim_end()` は同じ動作ではない。

### 5.2 探索器とテーブルの再利用

- solverが前回の探索状態を正しくリセットできることを確認したうえで、インスタンスを再利用する。
- ミュータブルな探索器は、必要なら `PerThread<T>` のようなスレッド単位の所有方式を使う。
- テーブルの初期化を最初のユーザー操作から切り離し、起動時・パズル選択時の先行初期化を検討する。
- テーブルの中身や値の生成規則は変えず、初期化タイミングを変える。

### 5.3 探索内部の軽量化

- 探索状態の複製や同一座標の再計算を削減する。
- scratch bufferの再利用、不要なヒープ確保の除去を進める。
- ルックアップテーブルのアクセス局所性を改善する。
- 探索の候補順、枝刈り条件、終了条件を変えずに、データ構造をより効率的なものへ置き換える。

### 5.4 初期化と実際の生成の分離

初回のテーブル構築時間と、2回目以降のスクランブル生成時間は分けて測定する。初回だけ遅い問題には先行初期化が有効な可能性があるが、定常生成が遅い問題には別の対応が必要。

### 5.5 計測

- 初回WASMロード・WASM初期化・パズルテーブル初期化・スクランブル生成・Worker往復・キュー格納を可能な範囲で分離する。
- 代表パズルごとに初回と2回目以降を複数回測定する。
- 平均だけでなく中央値やばらつきも記録する。
- `先行生成完了` をユーザーが次のスクランブルを使える状態になるまでの主要指標として扱う。
- 実測していない改善を「高速化した」と表現しない。

---

## 6. 4×4の遅さについて、現時点で確認できていること

4×4は次の事情がある。

1. `src/scramble_worker.rs::sora_initialize_scramble_worker` は、選択中パズルのテーブルをWorker内で先行初期化する。4×4 / 4×4 BLDでは `threephase::Search::init()` を呼び出し、初回生成より前にthreephaseテーブルを構築する。
2. `vendor/tnoodle-rs/src/threephase/tables.rs` の `TABLES` は `LazyLock` である。先行初期化を行わない場合は最初の検索時に構築されるが、現在のアプリ経路では初期化要求の中で明示的に構築する。
3. `CubePuzzle` はすでに `four_searchers: PerThread<threephase::Search>` を持つ。4×4 solverの単純なインスタンス再利用を追加する段階ではない。
4. 4×4はthreephaseで縮約した後、最後にmin2phaseで3×3を解く。現行呼び出しの `1_000_000` と `500` は、min2phase API上のphase 2 probe上限・下限であり、ミリ秒ではない。
5. vendored crateはdefaultで `parallel` featureを有効にし、Rayonを使う。ただし、実際のWASM Worker内で何スレッド使われているかは未計測。WASMで並列化されていると決めつけない。

次の調査では、**phase 1、phase 2、phase 3、最後のmin2phase、Worker往復**を分けて計測し、同時にRayonの実スレッド数を記録する。テーブル初期化時間はWorkerの `パズル探索テーブルの先行初期化が完了しました` ログで別に確認できる。初回だけの遅さと、毎回の生成時間を混ぜて判断しない。

WCAの公式Scramblesページも、4×4の初期化・生成に時間がかかることと、テーブルのキャッシュ後は後続生成が速くなることを説明している。ただし、soraのWASM実行環境での所要時間は実測して判断する。

---

## 7. 現在のHEADで把握している修正・整合性課題

このセクションは、次の最適化を始める前に見落とさないためのメモ。

### 7.1 Square-1の構造変更に伴うコンパイルエラー（修正済み）

`SquareOnePuzzle` に `searchers: PerThread<sq12phase::Search>` を追加した際、ユニット構造体として参照していた `solved()`、`draw()`、unit testの箇所でE0423が発生していた。

この修正は `c371d428dcb7ef6a18ff44be64561c008e615b86` で適用済み。現在のソースでは `SquareOnePuzzle::new()` でインスタンスを生成してtraitメソッドを呼ぶ。以後、構造体にフィールドを追加・変更する場合は、同ファイル内の描画・状態生成・テストも含めて値参照が残っていないか確認すること。

### 7.2 既存ドキュメントとソースの不一致

- `docs/ARCHITECTURE.md` にはWorkerのファイルを `public/scramble-worker.js` とする記述があるが、現在のファイルは `public/scramble-worker-bootstrap.js`。
- 同ドキュメントには `src/api.rs` の説明があるが、現在のroot `src/` にそのファイルは確認できない。
- `README.md` は `docs/API.md` へのリンクを含むが、現在のtreeにそのファイルは確認できない。
- `vendor/tnoodle-rs/UPSTREAM.md` は3×3にTNoodleの200ms minimum search timeを設定していると記載しているが、現在の `cube.rs` は `min_search_time: Duration::ZERO`。また `vendor/tnoodle-rs/README.md` はデフォルトで最初に見つかった解を使うと説明しており、両者が矛盾している。現行コードの値はゼロである。

これらは今回の文書追加では修正していない。今後ドキュメントを更新するときは、ソースの現状を確認してから直す。

---

## 8. 変更前後に必ず通すレビュー項目

スクランブル生成に関係する変更では、コード差分だけでなく以下を確認する。

### 正当性
- [ ] 生成した手順を初期状態に適用すると、solverが意図したランダム状態と一致する。
- [ ] 状態がパズルの合法状態空間に属する。
- [ ] WCAの最小距離条件を満たす。
- [ ] BLDのランダム向き、Square-1のslashability、各パズル固有条件を満たす。
- [ ] ランダム状態のサンプリング確率に偏りを導入していない。
- [ ] ランダムターン方式のムーブ数・候補集合・冗長手回避を不当に弱めていない。

### 互換性
- [ ] 同じseedに対する既存fixtureの出力・振る舞いが保たれている（そのパズルがseed再現性を保証する場合）。
- [ ] 手順のパース、適用、SVG描画、状態判定が整合している。
- [ ] PUZZLES key、registry key、保存済みデータとの対応が保たれている。
- [ ] Workerのメッセージ形式、要求ID、エラー処理、キュー分離が保たれている。
- [ ] Java版TNoodleとの差異を意図せず増やしていない。

### 性能
- [ ] 初回初期化と定常生成を別々に計測した。
- [ ] Workerを使った先行生成完了時間を比較した。
- [ ] 1回の結果だけでなく複数回の測定を比較した。
- [ ] 速度向上と引き換えにメモリ使用量が大幅に増えていない。
- [ ] 未計測の速度向上を主張していない。

### テスト
利用可能な検証環境が戻った後、少なくとも以下を実行する。

~~~sh
cargo fmt --all -- --check
cargo test --all-targets
cargo test -p tnoodle-rs
trunk build --release
~~~

`tests/tnoodle_differential.rs` と `tests/fixtures/puzzles.json` はJava TNoodle由来の記録済みfixtureとの互換性確認に使う。vendored crate側にはmulti-threaded / cacher / property testもある。fixture一致だけで統計的な等確率性すべてを証明できるわけではないため、分布を変える可能性のある変更は別途、数学的な根拠と統計・property testを必要とする。

---

## 9. 今後の推奨調査・最適化順

1. **4×4 / 4×4 BLD:** phase 1〜3と最後のmin2phaseを個別計測し、実際に支配的な処理だけを最適化する。RayonのWorker内スレッド数も確認する。
2. **Square-1 / FTO / Skewb / Pyraminx / 2×2:** 選択時のテーブル先行初期化後、初回生成と定常生成の差を実測する。探索器再利用時の状態リセットと出力互換性を継続確認する。
3. **5×5〜7×7:** 今回の借用ムーブ名によるメモリ削減を、端末上の生成時間・割当量で比較する。
4. **Clock / Megaminx:** successor生成とAlgorithmBuilderの状態コピーを計測し、候補集合・Java互換順序・乱数消費を維持できる箇所だけを最適化する。
5. **Worker / 先行生成キュー:** パズル別にキューが揃うまでの待ち時間を測定し、バッチ件数・通信回数・メモリ使用量の均衡を調整する。

---

## 10. 参照するソース

| 領域 | ファイル |
|---|---|
| アプリのパズル一覧・振り分け・検証・SVG | `src/scramble.rs` |
| Worker・先行生成・計測 | `src/scramble_worker.rs` |
| WorkerのWASMロード・初期化 | `public/scramble-worker-bootstrap.js` |
| 起動時のWorker prewarm | `src/main.rs` |
| TNoodle共通Puzzle / random-turn / 距離判定 | `vendor/tnoodle-rs/src/scrambles/puzzle.rs` |
| RegistryとLazyLock | `vendor/tnoodle-rs/src/scrambles/registry.rs` |
| スレッドごとのsolver再利用 | `vendor/tnoodle-rs/src/scrambles/per_thread.rs` |
| Cube variant・2×2〜7×7・BLD/FMC | `vendor/tnoodle-rs/src/puzzle/cube.rs` |
| Square-1 | `vendor/tnoodle-rs/src/puzzle/square_one.rs`、`vendor/tnoodle-rs/src/sq12phase/` |
| Pyraminx / Skewb | `vendor/tnoodle-rs/src/puzzle/pyraminx.rs`、`pyraminx_solver.rs`、`skewb.rs`、`skewb_solver.rs` |
| Megaminx / Clock / FTO | `vendor/tnoodle-rs/src/puzzle/megaminx.rs`、`clock.rs`、`fto.rs`、`vendor/tnoodle-rs/src/fto3phase/` |
| 3×3 solver / random state | `vendor/tnoodle-rs/src/min2phase/` |
| 4×4 solver / tables | `vendor/tnoodle-rs/src/threephase/` |
| 互換性fixture | `tests/tnoodle_differential.rs`、`tests/fixtures/puzzles.json` |
| vendoredソースの由来・差異 | `vendor/tnoodle-rs/README.md`、`vendor/tnoodle-rs/UPSTREAM.md` |

このドキュメントは、最適化を止めるための禁止リストではない。**WCA条件・合法状態・既存互換性を守るべき境界を明確にし、その境界内で性能改善を積極的に行うための判断基準**として使う。
