# Fork 機能要件

zubo334/herdr fork 固有の機能を管理する。
upstream 同期時はここに示す機能を維持し、統合箇所が変わった場合は新しい構成に合わせて移植する。

## 1. Account Usage カラム

右側の Usage カラムで Codex、Claude Code、Z.AI、Antigravity、OpenCode Go、Vercel Token Pass のアカウント使用量を表示する。
サーバーが Rust プロバイダーで使用量を取得し、既存の account-usage.json を更新する。
描画時はサーバーが保持するスナップショットを読み、ファイル読み込みや API 呼び出しを行わない。

- 旧クライアントには ClientShellSnapshot.plugin_usage で従来の項目を送る。
- 新しいクライアントには任意の JSON メッセージ endpoint.usage.v1 で追加情報を送る。
- 接続先、接続世代、サーバーの起動識別子を照合し、SSH の接続先を切り替えてもデータを混在させない。
- 使用率、小数値、モデル別上限、リセット時刻、プラン、クレジット、取得エラーを表示する。
- カラムとポップアップではラベル欄と使用率欄を固定し、全プロバイダーのプログレスバーの位置と幅を揃える。
- 取得に失敗した場合は同じアカウントの直前の値を保持し、取得成功時刻と古い値であることを示す。
- カラムの見出しで折り畳み、タブバーの Usage ボタンで展開する。
- 開閉状態はクライアントの chrome preferences に保存し、初期状態は折り畳む。

既存のバイナリメッセージの構造は変更しない。
使用量の共有状態は JSON API の usage.get でも取得できる。

## 2. Rust による使用量取得

CodexBar のプロバイダー抽象と直接取得処理を crates/usage-core に移植する。
参照元は steipete/CodexBar のコミット 7447bc77c2497323d9c41e40164ce705533493c8 である。
OpenCode Go だけはコミット 785de55b56d4855d747ea06c5257d589a7b2d4ed、Vercel Token Pass だけはコミット 4fe80b9893462a85ea3a472f76afdcba2d913a27 の実装を参照する。
MIT の著作権表示とライセンス全文を同クレートに保持する。

| プロバイダー | 認証情報 | 取得方法 |
|---|---|---|
| Codex | 既存の Codex OAuth 認証ファイル | ChatGPT の使用量 API |
| Claude Code | 既存の OAuth 認証ファイル、または既定の macOS Keychain | Anthropic の使用量 API |
| Z.AI | API キー | Global または BigModel China の上限 API |
| Antigravity | agy が管理するログイン | `agy usage --json` の出力 |
| OpenCode Go | `OPENCODE_API_KEY`、または opencode が `opencode.db` に保存したログイン | OpenCode Go の使用量 API |
| Vercel Token Pass | `AI_GATEWAY_API_KEY`、または opencode の設定（`opencode.jsonc` / `opencode.json`）の `provider.vercel.options.apiKey` | AI Gateway のクレジット API（`token_pass`） |

認証情報は読み取り専用とし、Codex、Claude、opencode の CLI が管理する更新トークンを使用量取得のために交換しない。
期限切れの場合は CLI 側でログインを更新する。
取得とキャッシュ更新はペインの状態変化から独立して実行する。

単一の herdr バイナリから usage fetch、usage get、usage dashboard を使用できる。
plugins/usage-monitor はポップアップの起動だけを担当し、Node.js を必要としない。
裏のチャットペイン、スラッシュコマンドの解析、JSONL のトークン解析、context_usage の報告処理は廃止する。

設定、CLI、JSON の詳細は [Usage Monitor の説明](plugins/usage-monitor/README.md) を参照する。

## 3. Fork リリースワークフロー

`.github/workflows/fork-release.yml` — Linux/macOS/Windows バイナリを
ビルドし、Windows 版は ConPTY を同梱パッケージ化。preview チャネル
更新用の `preview.json` を生成。手動ディスパッチでバージョン指定可能。
ビルド前にリリースタグ、完全なコミット ID、コミット時刻を確定し、全バイナリとマニフェストで共有する。
fork タグを表示バージョンとビルド ID に用い、同一ビルドを再び更新候補として通知しない。

`.github/workflows/fork-tag-sync.yml` — 本家からの `sync: upstream` PR を既定ブランチへマージすると、そのマージコミットに fork タグを作り、Fork Release を明示的に起動する。
タグがすでに別のコミットを指している場合は停止し、公開済みのリリースは再作成しない。

fork の push と PR では、Linux/macOS/Windows のビルド・テストと Windows ConPTY パッケージ検証を実行する。
本家用のコミット件名検証、配布ドキュメント検証、issue 操作、Web サイト配信、Nix、Windows ARM64 インストーラー検証は本家リポジトリだけで実行する。
これらのワークフローファイルは upstream 同期用に保持する。

## 4. アップデートマニフェスト URL オーバーライド

`src/update.rs` と `src/remote/attach.rs` — 環境変数
`HERDR_UPDATE_MANIFEST_URL` および `HERDR_PREVIEW_MANIFEST_URL` で
upstream のハードコードされたマニフェスト URL を上書きし、
fork 独自のアップデートチャネルを配信可能にする。

## 5. fork 専用の導入・更新

配布元は zubo334/herdr の GitHub Releases を既定値とし、環境変数なしで動作する。
fork は全 OS で preview を使用する。旧設定の channel = "stable" は preview として読み込み、新たな channel set stable は拒否する。
本家の preview マニフェストを指定しても、fork バイナリの自己更新では拒否する。

Windows の復旧・新規導入は、fork の install.cmd または install.ps1 を使用する。

```bat
curl.exe -fL https://github.com/zubo334/herdr/releases/latest/download/install.cmd -o "%TEMP%\herdr-fork-install.cmd"
call "%TEMP%\herdr-fork-install.cmd"
```

Linux / macOS:

```sh
curl -fsSL https://github.com/zubo334/herdr/releases/latest/download/install.sh | sh
```

preview.json は自己更新用の object assets を、latest.json は Unix installer 用の flat assets と SHA-256 を提供する。
両方とも同じ preview ビルドを示し、latest.json を stable 配布には使用しない。
installer 3本もリリースに添付する。既存の installer 用 HERDR_MANIFEST_URL と、CMD bootstrap 用 HERDR_INSTALLER_URL の明示 override は維持する。

SSH の異 OS バイナリはクライアント自身のリリースタグから取得する。
既存クライアントのため、公開済みマニフェストの builds 履歴も引き継ぐ。
公開後の CI は Windows / Linux / macOS の実バイナリを取得し、更新 URL の環境変数を外して、既定設定と旧 stable 設定で更新不要になることを確認する。
