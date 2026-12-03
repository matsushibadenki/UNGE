# Dependency maintenance — 2026-10-12

## 日本語

開始時の作業ツリーはclean。Rust/Cargo 1.99.0、macOSで検証する。直接依存15種類の最新stable・MSRV・公開日時を公式crates.io APIから取得した。現行のすべての依存が最新版になったという意味ではない。

| 直接依存 | 更新前 | 今回の採用版 | 最新stable候補 |
|---|---|---|---|
| jsonschema (CI) | >=4.18,<5 | 同じ範囲（4.26.0で検証） | 4.26.0 |
| TypeScript (CI) | 5.9.3 | 7.0.2 | 7.0.2 |
| sha2 | 0.10.9 | 0.11.0 | 0.11.0 |
| pollster | 0.4.0 | 1.0.1 | 1.0.1 |
| serde_json | 1.0.151 | 1.0.154 | 1.0.154 |
| thiserror | 2.0.20 | 2.0.21 | 2.0.21 |
| uuid | 1.26.1 | 1.28.0 | 1.28.0 |
| Tauri | 2.11.6 | 2.11.6 | 2.12.3 |
| tauri-runtime-wry | 2.11.4 | 2.11.4 | 2.12.1 |
| tauri-build | 2.6.3 | 2.6.3 | 2.7.2 |
| wgpu | 27.0.1 | 27.0.1 | 30.0.1 |
| cosmic-text | 0.15.0 | 0.15.0 | 0.19.0 |
| schemars | 0.8.22 | 0.8.22 | 1.2.2 |

bytemuck 1.25.2、chrono 0.4.45、futures 0.3.34、serde 1.0.229は確認時の最新stableを維持。更新前後の推移依存は[lock差分](dependencies/2026-10-12-lock-changes.json)、採用版の公式情報は[解決版監査](dependencies/2026-10-12-resolved.json)、全直接依存の候補/MSRVは[直接依存監査](dependencies/2026-10-12-direct.json)を参照。取得日時は2026-10-12 JST。Cargo.lockが採用組み合わせの正本。

TypeScript 7.0.2はstrict IPC型チェックが成功したためCIの固定版を更新した。公式npm metadataのNode要件は>=16.20.0（CIはNode 22）。[公開元とintegrity](dependencies/2026-10-12-typescript.json)。

jsonschemaはCIの`>=4.18,<5`が最新stable 4.26.0を許可するため範囲は維持した。一時領域へ4.26.0を導入し、Schema契約6件とACX相互運用5件が成功した。[公式PyPIの版情報](dependencies/2026-10-12-jsonschema.json)。

### 互換性と次の移行

- sha2 0.11のDigest戻り値は従来のLowerHex実装を持たないため、各byteを2桁の小文字16進数で出力する。`sha256:` + 64桁のwire契約を維持する。空入力とabcの既知ベクトル、Rust/PythonのACX照合で検証する。sha2のMSRVは1.85、pollsterは1.69。Rust 1.99で検証し、古いRustの動作は保証しない。
- 一括の`cargo update`では、固定Tauri/Wryと新tauri-runtime 2.12.1のtraitが不整合になった。runtimeを2.11.3へ戻しても、tauri-macros/codegen 2.7.2が旧Tauriに存在しないUnexpectedMenuKindを生成して失敗した。runtime 2.11.3、build/macros/codegen 2.6.3、utils 2.9.3を復元した。[失敗した更新のコンパイル記録](dependencies/2026-10-12-rejected-update.log)。次回もCargo.lockを保護し、Tauri本体/Wry/runtime/build/macros/codegen/utilsを一組として更新する。lockだけの無条件更新は互換性を保証しない。
- 🟠 [Next] Tauri 2.12.3 / Wry 2.12.1へまとめて移行し、native入力、子WebView合成、reparent、dock/float、配置復元をmacOSで確認する。今回は旧組み合わせを維持した。
- 🟠 [Next] cosmic-text 0.19.0へ移行する。0.19でBuffer setterがlazyとなり、0.16でhinting API、0.17でfallbackが変わるため、整形タイミング・Glyph Atlas・3言語の欠字/クリップ/重なりを検証してからexact pinを変更する。今回は0.15.0を維持した。
- 🟠 [Next] wgpu 30.0.1へ段階移行する。27→28→29→30のAPI差とnative Surface/診断query/描画パイプラインを確認する。今回は27.0.1を維持した。Rust 1.99は`block 0.1.6`にstatic of uninhabited typeの将来互換性警告を出す。`cargo tree --workspace -i block@0.1.6`でwgpu-hal/metal経由と確認した。将来のRustでのエラー化に備え、wgpu移行時に確認する。現在のClippyは終了コード0。[警告記録](dependencies/2026-10-12-future-incompat.log)。
- 🟠 [Next] schemars 1.2.2の移行。現行はRootSchema/schemaモジュール、Draft7、definitions参照に依存する。型APIとgenerator設定を移植し、Schema/TypeScript生成差分と3,000例以上の判定一致を確認する。今回は0.8.22を維持した。
- ⭕️ [Pending] Windows/Linuxのnative Surface・入力・dock/floatと更新されたOS固有依存の実機検証。WASM実行と各crateの最低Rust版での検証も未実施。

### 検証

- `cargo fmt --all`、`cargo fmt --all -- --check`、`git diff --check`: 成功。
- `cargo test --workspace --locked` / `cargo test --workspace --all-features --locked`: それぞれ149件成功。通常実行のignored GPU4件は別に実行した。
- `cargo clippy --workspace --all-targets --locked -- -D warnings`とall-features版: 終了コード0。上記blockのCargo将来互換性警告は残る。
- `cargo run --locked -p unge-headless`: 42を確認。ACX Providerビルドと`python3 scripts/test_acx.py -v`: 5件成功。
- `cargo test --locked -p unge-render -- --ignored`: 実GPU4件成功。renderの2件、themesの1件、profilerの1件。CJK、2段階の画素密度、クリップ、重なり、テーマ切替、ピクセル、queryを確認。
- `python3 scripts/generate_contracts.py --check`: 17契約一致、生成成果物の変更なし。`scripts/test_contracts.py -v`: 6件成功、3,000例以上のPort値判定一致を含む。jsonschema 4.26.0でも契約6件とACX5件が成功。
- TypeScript 7.0.2でstrict型検査成功。Node 26.10.0とCI相当のNode 22.23.3で確認。
- Panel / Group / Accessible graph / Execution UIの3言語回帰が成功。既存Playwright＋インストール済みChromeでProperties UIの3言語・両テーマ・狭い幅・保存・検証・競合・下書き・JSON・選択競合/回復が成功。
- macOS native Surface診断（debug build）: Apple M4 / Metal、10,000ノード・30,000エッジ、3言語・両テーマ・2段階のZoomの12条件×30フレーム＝360件成功。スキップ0、欠字・GPU Validationエラーなし。[生データ](dependencies/2026-10-12-surface.json)。動作確認として記録し、性能改善率や60FPS認定には使用しない。操作入力とdock/floatの手動再検証は今回未実施。Windows/Linux、WASM、最低Rust版は未検証。

### 一次資料

- [sha2 0.11 API](https://docs.rs/sha2/0.11.0/sha2/) — one-shot Digest API。
- [pollster 1.0.1 API/MSRV](https://docs.rs/pollster/1.0.1/pollster/) — block_onを維持。
- [Tauri 2.12.3 release](https://github.com/tauri-apps/tauri/releases/tag/tauri-v2.12.3)。
- [wgpu releases](https://github.com/gfx-rs/wgpu/releases)。
- [cosmic-text changelog](https://github.com/pop-os/cosmic-text/blob/main/CHANGELOG.md)。
- [schemars 1.2.2 API](https://docs.rs/schemars/1.2.2/schemars/)。

## English

This maintenance batch updates TypeScript (CI), sha2, pollster, serde_json, thiserror, uuid and compatible transitive dependencies. SHA-256 receipts retain the same lowercase 64-digit encoding. It does not upgrade every dependency to the latest stable release. The pinned Tauri stack was restored after runtime trait and code-generation incompatibilities; migrate the entire stack together. wgpu 30, cosmic-text 0.19 and schemars 1.2 require separate API, rendering and schema migrations. Candidate versions, MSRVs and lock changes are recorded in the linked JSON audit files. Rust workspace tests (149 in each feature configuration), Clippy, four real-GPU tests, 17 generated contracts, ACX, strict TypeScript and three-language UI regressions pass. jsonschema 4.26.0 also passes all schema and ACX checks. The macOS native Surface check passes 360 frames across 12 language/theme/zoom conditions on Apple M4/Metal (debug build, zero skipped frames). This is a functional check, not a performance certification. A future-Rust warning from block 0.1.6 remains in the wgpu/Metal dependency chain. Native Windows/Linux, WASM and minimum-toolchain verification remain pending.

## 简体中文

本次维护更新TypeScript（CI）、sha2、pollster、serde_json、thiserror、uuid及兼容的间接依赖。SHA-256 Receipt仍采用相同的64位小写十六进制格式，并非所有依赖均已升级到最新stable版本。Tauri runtime trait及代码生成出现不兼容后，已恢复固定的Tauri组合；后续需整体迁移。wgpu 30、cosmic-text 0.19和schemars 1.2需要分别验证API、渲染和Schema迁移。候选版本、最低Rust版本及lock差异见关联JSON审计文件。两种feature配置各149项Rust测试、Clippy、4项实际GPU测试、17种生成契约、ACX、strict TypeScript及三语UI回归均通过。jsonschema 4.26.0也通过全部Schema和ACX检查。macOS原生Surface在Apple M4/Metal上通过12组语言／主题／缩放条件的360帧检查，跳过0帧；此debug构建用于功能验证，不用于性能认证。wgpu/Metal间接依赖block 0.1.6仍有未来Rust兼容性警告。Windows/Linux原生交互、WASM及最低工具链验证仍待完成。

## 2026-10-14: Tauri一式の移行

Tauri 2.12.3、runtime／runtime-wry 2.12.1、build／macros／codegen 2.7.2、utils 2.10.1、Wry 0.57.0、Tao 0.37.1へまとめて移行した。ホストのTauri／runtime-wry／buildはexact pin、ライブラリーのtauri依存は既存の互換範囲を維持する。前回失敗したtraitと生成APIの不整合は、新しい組み合わせでコンパイルが通り解消した。[公式release](https://github.com/tauri-apps/tauri/releases/tag/tauri-v2.12.3)、[lock差分](dependencies/2026-10-14-tauri-lock.json)。最新版すべてへの更新ではない。

macOSでworkspace/all-features Rust152件、Clippy、17契約と3言語のPanel／Group／Accessible／Execution UI回帰が成功。新しいdebugホストのMetal Surfaceは12条件×30＝360成功サンプル、スキップ0。近景／全体、3言語、両テーマを含む。[Surfaceデータ](dependencies/2026-10-14-tauri-surface.json)。GPU実装自体は今回変更していない。Surfaceの時間はdebugでの動作確認で、速度比較やFPS認定に使わない。

実アプリのQAはBrowserではなく、macOSの一時 .app とCUAを使用した。tauri://localhostの画面・nativeグラフが表示され、切り離し→浮動パネルから追加（6→7ノード、revision 1）→Undo（6ノード、revision 2）→再ドッキングが成功。グラフ上のドラッグでrevision 3とインスペクター追従を確認。通常終了でfloating=trueを保存し、別プロセスで再起動して「設定パネルをドッキング」の浮動ウインドウを確認した。既存の個人用配置は使わず、`UNGE_PANEL_PREFERENCES=/tmp/unge-tauri-qa-layout.json` で隔離した。検証アプリは終了した。

`UNGE_PANEL_PREFERENCES` はサンプルホストの任意の保存先指定。未設定なら従来のapp_config_dir、別ウインドウモードでは従来どおり配置保存なし。実配置ファイルを試験で変更しないための設定で、Document／IPCの形式は変えない。指定先のファイル保存権限と運用はホストが管理する。

一時 .app 起動時にmacOSの `sandbox_extension_issue_file_to_process failed` がstderrへ出た。画面・IPC・reparent・描画操作は成功した。正式な署名付き配布バンドルの検証は別途必要。Window寸法の全組み合わせ・複数モニター・Windows/Linux・WASM・最低Rust版は未検証。wgpu由来のblock将来互換性警告も引き続き残る。

English: The Tauri stack now consistently uses 2.12.3 / runtime and runtime-wry 2.12.1 / build, macros and codegen 2.7.2 / utils 2.10.1, with Wry 0.57.0 and Tao 0.37.1. Previous runtime/codegen incompatibilities are resolved. 152 Rust tests, strict Clippy, 17 contracts and three-language UI regressions pass. Native debug Surface passes 360 samples. macOS CUA confirms floating/docking, shared edits, undo, native dragging and floating-mode restoration after restart. An optional UNGE_PANEL_PREFERENCES path isolates QA storage. Temporary-app macOS sandbox-extension warnings are recorded; signed distribution bundles, other operating systems, multi-monitor geometry and minimum toolchains remain unverified. This is not a latest-version or FPS claim.

简体中文：Tauri整组迁移至2.12.3，runtime／runtime-wry 2.12.1，build／macros／codegen 2.7.2，utils 2.10.1，Wry 0.57.0及Tao 0.37.1。之前runtime／codegen不兼容已解决。152项Rust测试、严格Clippy、17项契约及三语UI回归通过。原生debug Surface通过360样本。macOS CUA确认浮动／停靠、共享编辑、Undo、原生拖动和重启后浮动模式恢复。可选UNGE_PANEL_PREFERENCES路径隔离QA配置。已记录临时app的macOS sandbox-extension警告；签名分发包、其他OS、多屏位置及最低工具链未验证。不代表全部最新版或FPS认证。

## 2026-10-19: 文字描画とstableパッチ更新

開始時の作業ツリーはclean。公式レジストリで[直接依存15種の最新stable/MSRV](dependencies/2026-10-19-direct.json)を再確認し、[追加・更新した30解決版](dependencies/2026-10-19-resolved.json)はすべてstable、yankなし。[全lock差分](dependencies/2026-10-19-lock.json)。Rust/Cargo 1.99.0、macOSで検証した。すべての依存が最新版になったという意味ではない。

| 直接依存 | 更新前 | 採用版 | 公式MSRV |
|---|---|---|---|
| cosmic-text | 0.15.0 | 0.19.0 (exact) | 1.89 |
| sha2 | 0.11.0 | 0.11.1 | 1.88 |
| Tauri | 2.12.3 | 2.12.4 (ホストexact) | 1.90 |
| tauri-runtime-wry | 2.12.1 | 2.12.2 (exact) | 1.90 |
| tauri-build | 2.7.2 | 2.7.3 (exact) | 1.90 |

Tauriはruntime 2.12.2、build/macros/codegen 2.7.3、utils 2.10.2に揃えた。Wry 0.57.0、Tao 0.37.1は維持。公式パッチreleaseは空pathのIPC/asset handlerやmobile応答処理の修正を含む。[Tauri 2.12.4 release](https://github.com/tauri-apps/tauri/releases/tag/tauri-v2.12.4)。既存のRust共有Document、View所有権、revision、命令、IPC契約は変更していない。

cosmic-text 0.19の遅延setterに合わせ、内部のset_wrap/set_textからFontSystem引数を除き、shape_until_scroll後にlayout_runsを読み、確定したGlyphをキャッシュする。Rendererの公開呼び出しとAtlasの容量制限は維持する。公開再エクスポートのcosmic-text型も0.19へ変わるため、旧Bufferを直接操作する取り込み先は移行が必要。フォントfallbackや字形幅の完全一致は保証しない。[3言語の取り込み手順](GPU_TEXT.md)、[公式変更履歴](https://github.com/pop-os/cosmic-text/blob/main/CHANGELOG.md)、[0.19 API](https://docs.rs/cosmic-text/0.19.0/cosmic_text/)。

検証結果は[一覧](dependencies/2026-10-19-verification.json)。

- 🟢 [Done] cargo fmtとfmt check、workspaceテストは標準/all-featuresで各152件成功。Clippyは標準/all-featuresのall-targetsと-D warningsで終了コード0。
- 🟢 [Done] 指定の`cargo test --locked -p unge-render --test render -- --ignored`で実GPU2件、themes/profileのignoredも2件成功。CJK、1倍/2倍の画素密度、クリップ、重なり、再利用、テーマ、queryを確認。
- 🟢 [Done] debug native SurfaceはApple M4/Metal、10,000ノード/30,000エッジ、3言語・両テーマ・2段階Zoomの12条件×30＝360フレーム成功、スキップ0、欠字/GPU Validationエラーなし。[生データ](dependencies/2026-10-19-surface.json)。性能比較や60FPS認定には用いない。
- 🟢 [Done] headlessで42、ACX相互運用5件、17契約の生成差分なし、Schema検証6件（3,000例以上の値判定一致）。最新stable jsonschema 4.26.0でもSchema6件成功。TypeScript 7.0.2/jsonschema 4.26.0は引き続き最新stable、CI指定の変更なし。
- 🟢 [Done] 3言語のPanel/Group/Accessibility/Execution UI回帰、TypeScript strict検査、Chrome上のProperties UI（アイコン/tooltip/focus/dock制御、両テーマ、狭い幅、保存、競合、下書き、選択競合/回復）が成功。
- 🟠 [Next] wgpu 27.0.1→30.0.1。複数majorのSurface/Device/診断query/パイプライン移行を別単位で検証する。wgpu-hal/Metal経由のblock 0.1.6の将来Rust互換性警告は残る。
- 🟠 [Next] 直接依存のschemars 0.8.22→1.2.3。RootSchema、Draft7、definitionsを維持するgenerator移植と公開Schemaの互換性検証が必要。Tauriの推移依存schemars 1.2は今回1.2.3へ更新済みだが、直接依存の移行完了ではない。
- ⭕️ [Pending] Windows/Linux、WASM、最低Rust版、署名配布、多モニターの実機検証。

今回のTauriパッチでnative入力/dock/floatの手動再操作は実施していない。前回の手動検証結果とは分けて扱う。

English: This batch upgrades cosmic-text 0.15→0.19, sha2 0.11.0→0.11.1 and the pinned Tauri stack to 2.12.4 / runtime(-wry) 2.12.2 / build, macros, codegen 2.7.3 / utils 2.10.2. Thirty newly resolved versions are stable and not yanked. Buffer setters now defer shaping; the renderer explicitly completes layout before caching glyphs. Hosts using re-exported cosmic-text Buffer APIs must migrate; glyph metrics may change. Both Rust configurations pass 152 tests, strict Clippy passes, four real-GPU tests and 360 debug Surface frames pass, with no skipped frames or missing benchmark glyphs. Generated contracts remain identical; schema, ACX, strict TypeScript and three-language UI regressions pass. Direct schemars 1.2.3 and wgpu 30 migrations remain Next; block 0.1.6 still has a future-Rust warning. Native input/docking was not manually repeated. Other OSes, WASM, minimum toolchains, signed distribution and multiple monitors remain unverified. No FPS or performance improvement is claimed.

简体中文：本次将cosmic-text 0.15升级至0.19、sha2 0.11.0升级至0.11.1，并将Tauri整组固定至2.12.4／runtime(-wry) 2.12.2／build、macros、codegen 2.7.3／utils 2.10.2。30个新解析版本均为stable且未yank。Buffer setter现在延迟整形；Renderer在缓存Glyph前明确完成排版。直接使用重新导出的cosmic-text Buffer API的宿主需迁移，字形宽度可能变化。两种Rust配置各152项测试、严格Clippy、4项实际GPU测试及360帧debug原生Surface检查均通过，跳过0帧且无基准缺字。生成契约无变化，Schema、ACX、strict TypeScript及三语UI回归通过。直接依赖schemars 1.2.3和wgpu 30迁移仍属Next；block 0.1.6的未来Rust警告仍存在。此次未手动重复原生输入／停靠操作，其他OS、WASM、最低工具链、签名分发及多屏仍未验证。不代表FPS或性能改善认证。

## 2026-10-26: UUIDの互換更新と全依存監査

開始時からCargo.lock、文字描画、ACX永続化などに未コミット変更があったため、その内容を保護して小さい更新単位に限定した。Cargo.lockの開始時コピーとの差分はuuid 1.28.0→1.29.0と、Cargoがcssparser-macros 0.7.1の既存許容範囲`>=2,<4`から選んだsyn 3.0.9→2.0.119の参照変更のみ。synの既存解決版自体は削除していない。manifestのexact pinは変更していない。

[公式release](https://github.com/uuid-rs/uuid/releases/tag/v1.29.0)と公式crate配布ソースを比較した。変更はNonNilUuidのversion別constructor追加であり、UNGEが利用する既存Uuid v4生成・parse・表示・serde実装に変更はない。MSRVは1.89.0のまま。Rust 1.99.1／macOSで検証する。Document ID、ACX commit/Receipt形式、再送契約を維持する。

[455種のCargoレジストリ依存のstable候補・MSRV・保留記録](dependencies/2026-10-26-audit.json)を保存した。build metadataとprereleaseを区別して選定し、yank版を除外した。これは全候補への移行完了を意味しない。開発・ビルド・OS別の推移依存も含む。TypeScript 7.0.2とjsonschema 4.26.0は公式npm/PyPIで最新stableを確認し、CI指定を維持した。

- 🟠 [Next] Tauri 2.12.5／runtime-wry 2.12.3／build・macros 2.7.4とWry 0.57.1を一組として別途検証。NSIS修正を含む[公式release](https://github.com/tauri-apps/tauri/releases/tag/tauri-v2.12.5)を確認したが、native入力・dock/float・Surfaceを今回再検証していないため現行pinを維持する。
- 🟠 [Next] wgpu 30.0.1と直接schemars 1.2.3への移行は、既存のGPU／公開Schema回帰条件を維持して別単位で行う。他の互換な推移依存候補も、一次資料確認と関連検証を伴う次の小単位へ分ける。
- ⭕️ [Pending] Windows/Linux、WASM、最低Rust版、実電源断の検証。GPU／描画依存は変更していないため、今回の実GPU／Surface手動検証は未実施。block 0.1.6の将来Rust互換性警告は既知の保留事項。

標準／all-featuresのworkspace Rustテストは各169件成功（failed 0、ignored 6）。ignoredは既存GPU4件と親テストが別プロセスで呼ぶ補助入口2件。両構成のall-targets Clippy（`-D warnings`）は終了コード0。`cargo fmt --all`／fmt check、17生成契約の一致、Schema6件、再起動／Provider切り替えを含むACX stdio6件、TypeScript 7.0.2 strict、headlessの42を確認した。`git diff --check`も成功。

English: With existing uncommitted renderer and durable-ACX work preserved, this small batch updates uuid 1.28.0→1.29.0. Official release/source changes add NonNilUuid constructors; existing UUID v4 generation, parsing, formatting and serialization remain unchanged. MSRV stays 1.89.0. Cargo also reselects the already-present syn 2.0.119 for cssparser-macros' >=2,<4 requirement. Exact pins remain intact. The linked audit covers 455 registry crate names and their stable candidates/MSRVs, including build/dev/transitive dependencies. TypeScript 7.0.2 and jsonschema 4.26.0 remain current. Tauri/Wry, wgpu, direct schemars and other transitive updates require separate validated batches. Validation passes: 169 Rust tests in each workspace configuration, strict Clippy in both, formatting, 17 generated contracts, six schema tests, six ACX stdio tests including restart/rotation, strict TypeScript and headless output 42. No GPU/Surface manual checks were performed; other OSes, WASM and minimum toolchains remain unverified.

简体中文：保留现有未提交的Renderer与ACX持久化修改，本批仅将uuid 1.28.0升级至1.29.0。官方release及源码差异为NonNilUuid新增构造函数；现有UUID v4生成、解析、格式和序列化实现未变，MSRV仍为1.89.0。Cargo还在cssparser-macros的>=2,<4范围内改用已存在的syn 2.0.119，exact pin不变。关联审计记录455种注册表依赖的stable候选及MSRV，包含开发／构建／间接依赖。TypeScript 7.0.2与jsonschema 4.26.0仍为最新stable。Tauri/Wry、wgpu、直接schemars及其他间接依赖需分批迁移验证。两种workspace配置各169项Rust测试、严格Clippy、格式检查、17项生成契约、6项Schema、6项ACX stdio（含重启／切换）、strict TypeScript和headless输出42均通过。此次未执行GPU／Surface手动检查；其他OS、WASM及最低工具链仍未验证。

## 2026-11-02: ビルド・CRC・シリアライズの互換更新

開始時の作業ツリーはclean。公式crates.ioで455種のレジストリ依存（直接・推移・開発・ビルド・OS別）を再確認した。[候補・MSRV・採用／保留理由](dependencies/2026-11-02-audit.json)。今回の小単位は以下の4解決版のみ。manifest、Tauri／cosmic-text／schemarsのexact pin、Document／IPC／Receipt契約は変更していない。

| 推移依存 | 更新前 | 採用stable | 公式MSRV |
|---|---|---|---|
| cc | 1.8.0 | 1.10.0 | 1.65.0 |
| find-msvc-tools | 0.1.14 | 0.1.15 | 1.65 |
| crc32fast | 1.5.2 | 1.5.4 | 1.63 |
| erased-serde | 0.4.10 | 0.4.11 | 1.68 |

公式配布ソースのCHANGELOG／差分を確認した。ccはlibtool追加、compiler flag順序・LTO・環境変数・jobserver待機等の修正を含み、find-msvc-tools 0.1.15のWindows binding追加を要求する。crc32fastは短い入力・AArch64／x86経路の内部最適化と境界保護を含む。erased-serdeは`collect_str`を元serializerへ転送する修正で、3言語とemojiを含む通常serde_jsonとの出力一致を確認した。公開API移植は不要。

一次資料は各公式crate配布：[cc 1.10.0](https://crates.io/api/v1/crates/cc/1.10.0/download)、[find-msvc-tools 0.1.15](https://crates.io/api/v1/crates/find-msvc-tools/0.1.15/download)、[crc32fast 1.5.4](https://crates.io/api/v1/crates/crc32fast/1.5.4/download)、[erased-serde 0.4.11](https://crates.io/api/v1/crates/erased-serde/0.4.11/download)。releaseページ取得ができなかったため、配布ソース内の変更履歴と前版ソース比較を根拠とした。CRCはTauri icon用PNG／flate2、erased-serdeはTauri設定、ccはObjective-C例外helper等の経路で使用される。wgpu／文字描画依存は変更していない。

[独立検証と再現用ソース](dependencies/2026-11-02-probe.json)：CRC 4,272入力（16段階のalignment、長さ0〜256と境界・最大65,536byte）について、独立したIEEE CRC32のbit計算とone-shot／7byte分割／combineを照合。既知ベクトルも一致。ccでCを実際にコンパイル／リンクしてRustから呼び42を確認した。これらはmacOS／Rust 1.99.1での機能検証で、性能改善率の主張には使用しない。

標準／all-featuresのworkspaceテストは各169件成功（0失敗、6 ignored）、両構成のall-targets Clippy（`-D warnings`）は成功。cargo fmt／fmt check、17生成契約一致、Schema6件、Receipt再送・再起動／Provider切り替えを含むACX stdio6件、TypeScript 7.0.2 strict、headlessの42を確認。検証用Pythonにjsonschemaがなかったため一時venvへ4.26.0を導入して再実行し成功した。公式npm／PyPIでもTypeScript 7.0.2／jsonschema 4.26.0は最新stable、CI指定を維持。ignoredは既存GPU4件と、親テストから別プロセスで実行する補助入口2件。

- 🟠 [Next] Tauri 2.12.5／runtime-wry 2.12.3／build・macros 2.7.4とWry 0.57.1は引き続き一組としてnative Surface・入力・dock/floatを検証して移行する。wgpu 30.0.1と直接schemars 1.2.3も既存のAPI／Schema回帰条件を維持して別単位とする。他の候補も一次資料と関連回帰検証を伴って分割更新する。
- ⭕️ [Pending] Windowsのfind-msvc-tools／MSVC固有経路、他OS・CPU・WASM、最低Rust版の実機検証。今回のmacOS検証成功でこれらを完成扱いしない。GPU／Surface手動操作は今回未実施。block 0.1.6の将来Rust互換性警告は継続。

English: Starting from a clean tree, this batch updates only cc 1.8→1.10, find-msvc-tools 0.1.14→0.1.15, crc32fast 1.5.2→1.5.4 and erased-serde 0.4.10→0.4.11. Official registry metadata and distributed sources/changelogs were checked for 455 crate names. Exact pins and Document/IPC/Receipt contracts remain unchanged. Independent checks validate 4,272 CRC inputs against a bitwise oracle in one-shot/chunked/combine modes, multilingual collect_str serialization parity, and a C compile/link/call returning 42. Tauri/Wry, wgpu and direct schemars migration remain separate batches. Windows/MSVC-specific paths, other platforms/CPUs, WASM and minimum toolchains remain unverified. GPU/Surface manual checks were not repeated; the known block future-Rust warning remains. Both workspace configurations pass 169 tests, strict Clippy passes in both, formatting and 17 generated contracts pass, as do six schema tests, six ACX stdio tests, strict TypeScript and headless output 42. A temporary venv supplied missing jsonschema 4.26.0; the retry passed. This is not a full latest-version or performance certification.

简体中文：从clean工作区开始，本批仅更新cc 1.8→1.10、find-msvc-tools 0.1.14→0.1.15、crc32fast 1.5.2→1.5.4及erased-serde 0.4.10→0.4.11。已核对455种crate的官方注册表信息及采用版本的官方发布源码／变更记录。exact pin与Document／IPC／Receipt契约不变。独立验证包含4,272个CRC输入与逐bit参考计算的单次／分块／combine对照、多语言collect_str序列化一致性，以及C编译／链接／调用返回42。Tauri/Wry、wgpu与直接schemars仍需分批迁移。Windows/MSVC专用路径、其他平台／CPU、WASM及最低工具链仍未验证，此次未重复GPU／Surface手动检查。既有block未来Rust兼容性警告仍存在，两种workspace配置各169项测试及严格Clippy、格式、17项生成契约、6项Schema、6项ACX stdio、strict TypeScript及headless输出42均通过。验证环境缺少jsonschema，已在临时venv安装4.26.0并重试通过。不代表全部依赖最新版或性能认证。

## 2026-11-04: schemars 1.2.3への直接依存移行

- 🟢 [Done] core／executor／interaction／render／tauriの任意schema依存とcontractsのビルド依存を1.2.3にexact pin。Tauri-buildが必要とする0.8.22は残す。新規取得は公式crates.ioのschemars_derive 1.2.3とserde_derive_internals 0.30.0。後者は既存のsyn 3.0.9を使用し、他のバージョンは更新しない。
- `RootSchema`を`Schema`に移行し、Cowの型名をownedに変換。明示した`SchemaSettings::draft07()`で既存dialectを維持。Port値タグをconstから読み、型生成前に再帰rootの`#`を従来の名前付きdefinitions参照へ変換する。同名定義の競合は拒否。default／examples／const内の任意JSONを書き換えない。
- 14 root Schemaと4 Port値Schemaを移行前の保存物と比較。Schema位置だけでtitle／descriptionを除外、required順序を整列、単一値enumをconstへ変換すると一致。意味のあるプロパティ名や任意JSONにはこの正規化を適用しない。2つのTypeScript生成物はバイト一致。[hashと比較範囲](dependencies/2026-11-04-schemars.json)。生成Schemaのバイト列に依存するホストは取り込み時に更新する。
- 🟢 [Done] workspace/all-features Rust181件、fmt、all-targets Clippy（-D warnings）、17契約差分確認、Schema8件、ACX実stdio7件、バックアップ6件、TypeScript 7.0.2 strictが成功。Schema回帰は再帰参照の解決、入れ子Commandの拒否、root正規化の入力不変／競合拒否／任意JSON保持を追加。既存Port値3,068例のRust／Python判定照合も維持。
- ⭕️ [Pending] 他OS、WASM、最低Rust版。配布Cargo.toml上のschemars／deriveのrust-versionは1.74だが、全workspaceの最低版を認定するものではない。GPU実装は変更せず、GPU4件は今回明示再実行なし。block 0.1.6の将来互換警告とwgpu／Tauriの次段階移行は残る。

一次資料：[公式移行手順](https://graham.cool/schemars/migrating/)、[1.2.3の公開API](https://docs.rs/schemars/1.2.3/schemars/)、取得済み公式クレートのgenerate.rs／Cargo.toml。

English: Direct schemars dependencies are pinned to 1.2.3; Tauri retains its transitive 0.8.22. Explicit Draft 7 generation, named recursive definitions and const tags preserve the contract structure. Fourteen root and four port schemas match after scoped annotation/order/singleton-enum normalization; both TypeScript files remain byte-identical. All 181 all-feature Rust tests, strict Clippy, formatting, 17 contracts, eight schema tests, seven real-stdio ACX tests, six backup tests and strict TypeScript pass. No GPU implementation changes or new Surface measurements. Other platforms, WASM and minimum-toolchain validation remain pending.

简体中文：直接schemars依赖固定为1.2.3，Tauri仍保留间接0.8.22。显式Draft 7、具名递归definition及const标签维持契约结构。14个root与4个Port Schema在限定注释／顺序／单值enum的规范化后相同；两份TypeScript字节一致。181项all-features Rust测试、严格Clippy、格式、17项契约、8项Schema、7项实际stdio ACX、6项备份及strict TypeScript通过。GPU实现未改变，未重新测量Surface。其他平台／WASM／最低工具链仍待验证。

## 2026-11-09: UUID・圧縮・ビルド依存のstable更新

開始時の作業ツリーはclean。公式crates.ioで直接・推移・開発・ビルド・OS別依存455種のstable候補とMSRVを再確認し、3解決版のみ更新した。[全候補と採用／保留判断](dependencies/2026-11-09-audit.json)。manifestのexact pin、Tauri 2＋Rustの所有権、Document／IPC／Receipt／保存形式は変更していない。Cargo.lockの差分も以下の3件だけである。

| 依存 | 更新前 | 採用stable | 公式MSRV |
|---|---|---|---|
| uuid | 1.29.0 | 1.29.1 | 1.89.0 |
| flate2（推移） | 1.1.10 | 1.1.11 | 1.67.0 |
| cc（ビルド／推移） | 1.10.0 | 1.11.1 | 1.65.0 |

- uuidの[公式release](https://github.com/uuid-rs/uuid/releases/tag/v1.29.1)はv7単調性の修正、borsh feature非推奨化、lint修正を含む。UNGEで使うv4生成とserde実装のソースは前版と一致し、1,000回の生成／文字列／JSON往復も成功。v7やborshの採用を追加したものではない。
- flate2の公式配布CHANGELOG／差分はgzipのheader読取進捗・エラー処理、sync flushの境界処理、途中終了したwrite decoderの拒否等を含む。公開API移植は不要。不完全なstreamのfinishがUnexpectedEofとなる挙動は意図した修正として検証した。依存経路はTauriのPNG／icon／コード生成で、wgpu／文字描画依存を更新したものではない。
- ccの公式配布CHANGELOGはCodeView／source path remap、cl.exeの.cc引数処理、Linux GCCのmarch指定、WASM target parsing修正を含む。macOSでCを実コンパイル／リンクしてRustから42を取得し、Objective-C helper等を含むworkspaceもビルド・検証した。Windows/MSVC／Linux／WASM固有修正の動作は未検証。

公式配布ソース：[flate2 1.1.11](https://crates.io/api/v1/crates/flate2/1.1.11/download)、[cc 1.11.1](https://crates.io/api/v1/crates/cc/1.11.1/download)、[uuid 1.29.1](https://crates.io/api/v1/crates/uuid/1.29.1/download)。crate内のCHANGELOG／Cargo.tomlと前版ソースを確認した。MSRVは公開metadataであり、最小ツールチェーン実測によるworkspace最低版認定ではない。

[独立検証の再現用ソース](dependencies/2026-11-09-probe.json)：gzip／zlib／raw deflate、長さ0〜65,537byteの境界11条件でPython→Rustの33件とRust→Pythonの33件が一致。Rust側は3byte出力バッファと7byte入力分割を含み、切れたwrite decoderの全prefixを拒否した。UUIDとccの確認も同じprobeに記録した。速度改善率の主張には用いない。

Rust 1.99.1／macOSで標準・all-featuresのworkspace各188件成功（失敗0、ignored 7）。両構成all-targets Clippy（-D warnings）、fmt／fmt check、17生成契約一致、Schema8件、実stdio ACX7件、バックアップ12件、TypeScript 7.0.2 strict、headlessの42、diff checkが成功。ignoredのうち3件は親テストから実プロセスで起動する補助入口、4件は今回変更していないGPUテスト。新しいSurface／native入力の手動再検証は未実施。

TypeScript 7.0.2とjsonschema 4.26.0は公式npm／PyPIで引き続き最新stable、CI指定を維持した。Tauri 2.12.5一式／Wry 0.57.1、wgpu 30.0.1、brotli 9.1.1／decompressor 6.3.0、tokio 1.54.1等の候補は別の小単位で一次資料と関連回帰を確認して移行する。Tauri exact pinはnative Surface・入力・dock/float・永続復元の組合せ検証まで維持する。直接schemars 1.2.3への移行は11月4日に完了済みで、Tauriが必要とする旧majorを無条件に除去しない。

- 🟢 [Done] 上記3件の採用とmacOSでの互換性検証。
- 🟠 [Next] Tauri／Wry一式、wgpuと他の推移候補の段階移行。既知のblock 0.1.6将来Rust互換性警告もwgpu移行時に確認する。
- ⭕️ [Pending] Windows/Linux、他CPU、WASM、最低Rust版と正式配布の実機検証。

English: From a clean tree, this batch updates only uuid 1.29.0→1.29.1, flate2 1.1.10→1.1.11 and cc 1.10.0→1.11.1 after checking official sources/changelogs and registry metadata for 455 crate names. UUID v4/serde sources remain identical; v7 fixes and borsh deprecation do not enable new UNGE features. flate2 fixes stream/header/flush handling and rejects truncated write streams. Independent Python/Rust gzip/zlib/deflate checks pass 33 cases in each direction, alongside 1,000 UUID roundtrips and a C compile/link/call. Both workspace configurations pass 188 tests; strict Clippy, formatting, 17 contracts, eight schema tests, seven ACX stdio tests, twelve backup tests, strict TypeScript and headless output 42 pass. Exact pins and wire/storage contracts remain unchanged. Tauri/Wry, wgpu and other candidates require separate validated batches; direct schemars 1.2.3 migration is already complete. GPU/Surface/input manual checks were not repeated; other platforms/CPUs, WASM and minimum toolchains remain unverified. No full latest-version or performance claim is made.

简体中文：从clean工作区开始，核对455种crate的官方注册表metadata及采用版本的官方源码／变更记录后，仅更新uuid 1.29.0→1.29.1、flate2 1.1.10→1.1.11和cc 1.10.0→1.11.1。UUID v4／serde源码与前版相同；v7修正及borsh弃用未启用新功能。flate2修正stream／header／flush边界并拒绝截断write stream。Python／Rust的gzip／zlib／deflate双向各33项、1,000次UUID往返及C编译／链接／调用均通过。两种workspace配置各188项测试、严格Clippy、格式、17项契约、8项Schema、7项ACX stdio、12项备份、strict TypeScript及headless输出42通过。exact pin及wire／存储契约不变。Tauri/Wry、wgpu等候选需分批验证，直接schemars 1.2.3已完成迁移。此次未重复GPU／Surface／输入手动检查，其他平台／CPU、WASM及最低工具链仍未验证。不代表全部依赖最新版或性能认证。

## 2026-11-16 — UUIDパッチ

uuid 1.29.1 → 1.29.2（MSRV 1.89.0）。公式リリースの主な変更はjs featureのwasm64対応。macOSのUUID利用経路はworkspaceテスト、契約生成とACX再送で確認した。[公式リリース](https://github.com/uuid-rs/uuid/releases/tag/v1.29.2)

標準・all-features各195件、厳格Clippy（標準）、fmt、17生成契約、Schema8件、ACX7件、バックアップ12件、headless例が成功。公式レジストリでCargo依存455種、TypeScript 7.0.2、jsonschema 4.26.0を確認した。Tauri/Wryの候補は一式でのネイティブ操作検証、wgpu 30.0.2はAPI移行と実GPU検証が必要。互換な推移依存の候補は一次資料と関連回帰を確認する別バッチに残した。[候補・MSRV・保留理由](dependencies/2026-11-16-audit.json)

English: uuid 1.29.2 adds wasm64 support for the js feature upstream. Both macOS workspace configurations passed 195 tests each. Strict Clippy, formatting, contract generation, schema, ACX replay, backup and headless checks passed. wasm64, other platforms and minimum toolchains remain unverified.

简体中文：uuid更新至1.29.2，上游为js feature增加wasm64支持。macOS两种workspace配置各195项测试通过，严格Clippy、格式、契约生成、Schema、ACX重放、备份和headless检查均通过。wasm64、其他平台与最低工具链仍待验证。

## 2026-11-23 — ビルド・整数表記・CRC・UUID

開始時の作業ツリーはclean。公式crates.ioで直接・推移・開発・ビルド・OS別依存455種のstable候補とMSRVを確認した。採用した4解決版を表に示す。選定はprereleaseとyankを除外した。[全候補・採用版・保留条件](dependencies/2026-11-23-audit.json)。

| 依存 | 更新前 | 採用stable | 公式MSRV |
|---|---|---|---|
| cc | 1.11.1 | 1.11.3 | 1.65.0 |
| itoa | 1.0.18 | 1.0.19 | 1.68 |
| crc32fast | 1.5.4 | 1.5.5 | 1.63 |
| uuid | 1.29.2 | 1.29.3 | 1.89.0 |

ccの公式CHANGELOGでは、1.11.2にGCC／AddressSanitizerの変数統合への対処とtarget情報更新、1.11.3にMSVC archiver引数やUnix Debug環境表示の文書修正がある。itoaの公式releaseは非定数u32／u64／u128のno-panicリンク修正。crc32fastの公式ソース差分はAArch64 PMULLを使う複数stream処理を追加。uuidの公式releaseはserde byte sequence受入れ・deserializer整理、atomicsのない組み込みtargetの対応を含む。4件とも既存の依存範囲で解決し、アプリ側のAPI移植は不要だった。[cc release](https://github.com/rust-lang/cc-rs/releases/tag/cc-v1.11.3)、[itoa release](https://github.com/dtolnay/itoa/releases/tag/1.0.19)、[crc32fast公式配布](https://crates.io/api/v1/crates/crc32fast/1.5.5/download)、[uuid release](https://github.com/uuid-rs/uuid/releases/tag/v1.29.3)。

macOS arm64／Rust 1.99.1でCRC4,320入力を独立したIEEE CRC32のbit計算と照合した。16段階のalignment、0〜256byteと最大262,144byteの境界値について、one-shot・7byte分割・combineの3経路を検証。itoaは20,006個のsigned／unsigned 128bit整数表記を標準formatと照合し、UUIDは1,000回のv4／文字列／serde往復と不正JSON拒否を確認。ccによるCコンパイル／リンク／Rust呼出しは42を返した。[再現用ソースと結果](dependencies/2026-11-23-probe.json)。

標準・all-featuresのworkspaceテストは各195件成功（失敗0、ignored 7）。両構成all-targets Clippy（-D warnings）、cargo fmt／fmt check、17生成契約一致、Schema8件、ACX実stdio7件、バックアップ12件、TypeScript 7.0.2 strict、headlessの42、diff checkが成功。検証用Pythonのjsonschema不足は、一時venvへ公式stable 4.26.0を導入して解消し、関連検査を再実行して成功した。公式npm／PyPIでTypeScript 7.0.2／jsonschema 4.26.0も確認した。ignoredのうち3件は親テストから実行する補助入口、4件は今回未実行の既存GPUテスト。

Tauri 2.12.7／runtime-wry 2.12.5／build 2.7.6、pollster 1.0.3、wgpu 30.0.2などの候補は、一次資料確認・API移行・関連するnative Surface／入力／メニュー／共有保存／実GPU検証を伴う別バッチで進める。Tauri・cosmic-text・schemarsのexact pinは各組合せの検証まで維持する。crc32fastの現在の依存経路はTauriのPNG／icon処理。GPU実装と描画依存の移行は今回未実施で、GPU／Surface／native入力を再検証していない。Windows/MSVC、Linux、WASM、他CPU、最低Rust版はPending。既知のblock 0.1.6将来Rust互換性警告は継続する。

English: This batch updates cc 1.11.1→1.11.3, itoa 1.0.18→1.0.19, crc32fast 1.5.4→1.5.5 and uuid 1.29.2→1.29.3 after auditing 455 registry crate names and reviewing official releases/distributed sources. The macOS arm64 probe passes 4,320 CRC inputs in three modes against an independent bitwise reference, 20,006 integer-format comparisons, 1,000 UUID roundtrips, invalid UUID rejection and a C compile/link/call returning 42. Desktop-stack, pollster and wgpu candidates require their respective follow-up validation. Other platforms/CPUs, minimum toolchains, embedded-specific changes and the optional no-panic link configuration remain unverified. Both workspace configurations pass 195 tests and strict all-targets Clippy. Formatting, 17 generated contracts, eight schema tests, seven ACX stdio tests, twelve backup tests, strict TypeScript and headless output 42 pass. A temporary venv supplied missing jsonschema 4.26.0 and the checks passed on retry. GPU/Surface/input checks were not repeated.

简体中文：核对455种crate的官方stable候选及采用版本的release／发布源码后，更新cc 1.11.1→1.11.3、itoa 1.0.18→1.0.19、crc32fast 1.5.4→1.5.5及uuid 1.29.2→1.29.3。macOS arm64独立验证通过4,320个CRC输入的三种模式与逐bit参考计算对照、20,006项整数格式、1,000次UUID往返、不合法UUID拒绝及C编译／链接／调用42。桌面依赖组、pollster及wgpu候选需分别继续验证。其他平台／CPU、最低工具链、嵌入式专用修改及可选no-panic链接配置尚未验证。两种workspace配置各195项测试及严格all-targets Clippy、格式、17项生成契约、8项Schema、7项ACX stdio、12项备份、strict TypeScript和headless输出42通过。在临时venv补充缺少的jsonschema 4.26.0后，相关检查重试通过。此次未重复GPU／Surface／输入检查。

## 2026-11-30 — Tauri一式のstable移行

開始時に残っていた11月23日のCargo.lock／文書／監査ファイルの変更を保護し、その状態から差分を作成した。今回の単位はTauri・Wry・Taoと必須の推移依存。直接・推移・開発・ビルド・OS別を含む更新前455種、更新後との和集合460種の公式レジストリ候補を確認した。[全候補・採用版・MSRV・保留理由](dependencies/2026-11-30-audit.json)、[今回だけのlock差分](dependencies/2026-11-30-lock-changes.json)、[新規解決73版の公式metadata](dependencies/2026-11-30-resolved.json)。prerelease／yankは採用していない。

| 依存 | 更新前 | 採用stable |
|---|---|---|
| tauri | 2.12.4 | 2.13.0 |
| tauri-runtime / tauri-runtime-wry | 2.12.2 | 2.13.0 |
| tauri-build / codegen / macros | 2.7.3 | 2.8.0 |
| tauri-utils | 2.10.2 | 2.11.0 |
| wry | 0.57.0 | 0.58.2 |
| tao | 0.37.1 | 0.38.0 |

この組の公式MSRVはRust 1.92。検証環境は1.99.1で、1.92そのものの認定ではない。ホストの3つのexact pinを上表へ更新し、pin自体は維持した。過去にruntime trait／codegenの混在で失敗したため、build系も同時に解決する。現在のInputBridge、独立したキャンバス／設定WebviewWindow、共有Engineのコードは変更せずコンパイル・操作検証が成功した。coreへのUI／GPU依存追加、Document／Receipt／IPC／Schema契約変更はない。

一次資料：[Tauri 2.13.0](https://github.com/tauri-apps/tauri/releases/tag/tauri-v2.13.0)、[Wry 0.58.2](https://github.com/tauri-apps/wry/releases/tag/wry-v0.58.2)、[Tao 0.38.0](https://github.com/tauri-apps/tao/releases/tag/tao-v0.38.0)。Tauriにはメニュー関連API追加、WryにはmacOSのscheme／IPC handler等の寿命管理修正、TaoにはGTK更新とWindowsイベント処理修正がある。Linux側はGTK 0.19／glib系0.22／WebKit2GTK 3等へ移る。macOSでこれらのOS固有実行経路を検証済みとはしない。HTML／設定／iconの推移依存も親の要求範囲に沿って解決し、ホストビルドと実WebViewで確認した。各解決版のMSRVはリンクした公式metadataを参照。

標準／all-featuresのworkspaceテスト各195件、両構成のall-targets厳格Clippy、fmt／fmt check、17生成契約、Schema8件、ACX stdio7件、バックアップ12件、headlessの42、TypeScript 7.0.2 strict、UI4群の3言語回帰とCIのJS構文検査が成功。公式npm／PyPIでもTypeScript 7.0.2／jsonschema 4.26.0を確認し指定を維持した。[検証一覧・再試行・制限](dependencies/2026-11-30-verification.json)。GPUのprofileテストは最初にターゲット名を誤記し、正しい`--test profile`で再実行成功した。

実Metalのignored GPU4件が成功。native Surfaceはダーク／ライト×3言語×2ズーム、12条件×30＝360フレーム、スキップ0、欠字／GPU validationエラーなし。[生データ](dependencies/2026-11-30-surface.json)。debug buildの機能検証であり性能認定ではない。検証専用アプリでノード選択／移動、nativeメニューのUndo、3言語GPU文字、設定WebView表示、lightテーマ、追加／Undoによる共有revision更新を確認した。別の一時Documentでは、Tauriを2回起動してDocument／revision 1／値42／元Receipt／execute再送結果の一致を確認し、二重実行なし。CUAのstdio起動アプリへの座標入力は失敗したため通常起動で操作を検証した。キーボードショートカットとWebView内の言語ドロップダウン変更は今回認定していない。

- 🟢 [Done] macOSにおける上表の一式更新、Cargo.lock、native Surface／ポインター／メニュー／WebView／再起動再送の検証。
- 🟠 [Next] wgpu 27.0.1→30.0.2、pollster 1.0.1→1.0.3と残る候補を、一次資料確認・API移行・関連回帰の別単位で進める。描画／文字／Schemaの既存pinと親major制約は維持した。
- ⭕️ [Pending] Windows／Linux／mobile、WASM、他CPU、最低Rust版、署名配布・実マルチモニター／物理トラックパッド。既知のblock 0.1.6将来Rust警告はwgpu／Metal経由で残る。旧dock／reparent構成の検証は今回の独立ウインドウ構成の認定に含めない。

English: The coordinated desktop stack now resolves Tauri/runtime 2.13.0, build/codegen/macros 2.8.0, utils 2.11.0, Wry 0.58.2 and Tao 0.38.0. Exact pins and existing November 23 changes are preserved. Published MSRV is 1.92; validation used Rust 1.99.1 on macOS, with no application API edits. The linked audit covers 460 before/after crate names; 73 new resolutions are stable and not yanked. Both workspace configurations pass 195 tests and strict Clippy; formatting, 17 contracts, eight schema tests, seven ACX tests, twelve backup tests, strict TypeScript and three-language UI checks pass. Four real-Metal tests and 360 native Surface frames pass. Native pointer drag/menu Undo, three-language canvas text, Settings WebView/theme/add/Undo and shared revision updates were observed. Restart preserves the original receipt and execute replay without duplicate execution. Native keyboard shortcuts and WebView language-dropdown changes were not certified. Other target runtimes, minimum toolchains and distribution remain Pending; wgpu/pollster and unrelated candidates stay separate batches. Sources, retries and target limits are linked above.

简体中文：桌面依赖组统一更新为Tauri/runtime 2.13.0、build/codegen/macros 2.8.0、utils 2.11.0、Wry 0.58.2及Tao 0.38.0。保留exact pin及11月23日已有修改。官方MSRV为1.92，实际在macOS／Rust 1.99.1验证，无需修改应用API。审计覆盖更新前后460种crate，73个新解決版本均为未yank的stable。两种workspace配置各195项测试及严格Clippy、格式、17项契约、8项Schema、7项ACX、12项备份、strict TypeScript与三语言UI检查通过。实际Metal四项测试及native Surface 360帧通过。已观察指针拖动／菜单撤销、三语言画布文字、设置WebView／主题／添加／撤销与共享revision更新。重启后原Receipt与execute重放保持一致，无重复执行。此次未认证原生键盘快捷键及WebView语言下拉切换。其他平台运行路径、最低工具链和正式发布为Pending；wgpu／pollster及其他候选继续分批验证。一次资料、重试与限制见以上记录。
