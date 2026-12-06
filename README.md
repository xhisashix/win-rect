# win-rect

Windows 向けの軽量なキーボード主導ウィンドウタイリングツールです。  
トレイ常駐で動作し、2分割・3分割（1/3・2/3）・9対1分割（9/10・1/10）・中央配置・最大化をショートカットキーで実行できます。Windows 10/11 の DWM 見えない枠（Invisible Border）を自動補正するため、隙間なく画面端に吸着します。

詳細な内部設計は [docs/design.md](docs/design.md) を参照してください。

---

## 導入手順

### 1. クイックインストール（推奨・SmartScreen 警告なし）

ブラウザ経由で ZIP をダウンロードすると Windows Defender SmartScreen の警告が出る場合があります。PowerShell または Scoop から導入すると、インターネット由来のブロック属性（Mark of the Web）が付かずスムーズに起動できます。

#### 方法 A: PowerShell コマンドで導入

Windows PowerShell を開き、以下を貼り付けて実行します（`%LOCALAPPDATA%\win-rect` に展開し、既存の `config.toml` は保持したまま起動します）。

```powershell
$dir = "$env:LOCALAPPDATA\win-rect"
New-Item -ItemType Directory -Force -Path $dir | Out-Null
$zip = "$env:TEMP\win-rect.zip"
$url = (Invoke-RestMethod "https://api.github.com/repos/xhisashix/win-rect/releases/latest").assets.browser_download_url | Where-Object { $_ -like "*.zip" } | Select-Object -First 1
Invoke-WebRequest -Uri $url -OutFile $zip
$hadConfig = Test-Path "$dir\config.toml"
if ($hadConfig) { Copy-Item "$dir\config.toml" "$dir\config.toml.bak" -Force }
Expand-Archive -Path $zip -DestinationPath $dir -Force
if ($hadConfig) { Move-Item "$dir\config.toml.bak" "$dir\config.toml" -Force }
Remove-Item $zip -Force
Start-Process "$dir\win-rect.exe"
```

#### 方法 B: Scoop で導入

[Scoop](https://scoop.sh/) を利用している場合は、本リポジトリの [bucket/win-rect.json](bucket/win-rect.json) からインストールできます（スタートメニュー登録・`config.toml` の永続化対応）。

```powershell
scoop bucket add win-rect https://github.com/xhisashix/win-rect
scoop install win-rect/win-rect
```

#### 方法 C: ZIP を手動ダウンロードして導入

1. [Releases](https://github.com/xhisashix/win-rect/releases/latest) から `win-rect-*-x86_64-windows.zip` をダウンロードします。
2. ZIP を右クリック →「プロパティ」→「許可する（ブロックの解除）」にチェックを入れてから任意のフォルダ（例: `C:\Tools\win-rect\`）に展開します（未解除のまま `win-rect.exe` を実行して SmartScreen が出た場合は「詳細情報 → 実行」を選択してください）。
3. `win-rect.exe` をダブルクリックして起動し、タスクトレイにアイコンが表示されれば完了です。

> [!NOTE]
> リリースビルドはコンソールウィンドウを表示せずバックグラウンドで起動します。二重起動した場合は通知ダイアログを出して終了します。

### 2. ソースからビルドする場合

Windows 環境に [Rust (rustup / cargo)](https://www.rust-lang.org/) をインストールした上で、リポジトリ直下で以下を実行します。

```powershell
# ユニットテストの実行
cargo test

# リリースビルド（コンソール非表示・サイズ最適化）
cargo build --release
```

ビルドが成功すると `target\release\win-rect.exe` が生成されます。

#### macOS から Windows 向けにクロスコンパイルする場合

`rustup` と `mingw-w64` を導入し、`x86_64-pc-windows-gnu` ターゲットでビルドします（リンカ設定は [.cargo/config.toml](.cargo/config.toml) に記載済みです）。

```zsh
cargo build --release --target x86_64-pc-windows-gnu
```

ビルド成果物は `target/x86_64-pc-windows-gnu/release/win-rect.exe` に出力されます。

### 3. Windows 起動時の自動起動設定（任意）

1. `Win + R` で「ファイル名を指定して実行」を開き、`shell:startup` と入力して Enter を押します。
2. 開いたスタートアップフォルダに、`win-rect.exe` の**ショートカット**を作成して配置します。

---

## デフォルトのショートカット一覧

設定ファイル [config.toml](config.toml) の初期値は以下の通りです。

| 操作 | デフォルトキー | 説明 |
| :--- | :--- | :--- |
| 左半分 (`left_half`) | `Ctrl+Alt+Left` | 作業領域の左 1/2 に配置 |
| 右半分 (`right_half`) | `Ctrl+Alt+Right` | 作業領域の右 1/2 に配置 |
| 左 1/3 (`left_third`) | `Ctrl+Alt+D` | 作業領域の左 1/3 に配置 |
| 中央 1/3 (`center_third`) | `Ctrl+Alt+F` | 作業領域の中央 1/3 に配置 |
| 右 1/3 (`right_third`) | `Ctrl+Alt+G` | 作業領域の右 1/3 に配置 |
| 左 2/3 (`left_two_thirds`) | `Ctrl+Alt+E` | 作業領域の左 2/3 に配置 |
| 右 2/3 (`right_two_thirds`) | `Ctrl+Alt+T` | 作業領域の右 2/3 に配置 |
| 左 9/10 (`left_nine_tenths`) | `Ctrl+Alt+W` | 作業領域の左 9/10 に配置 |
| 右 9/10 (`right_nine_tenths`) | `Ctrl+Alt+Y` | 作業領域の右 9/10 に配置 |
| 左 1/10 (`left_tenth`) | `Ctrl+Alt+S` | 作業領域の左 1/10 に配置 |
| 右 1/10 (`right_tenth`) | `Ctrl+Alt+H` | 作業領域の右 1/10 に配置 |
| 中央配置 (`center`) | `Ctrl+Alt+C` | 現在のウィンドウサイズを維持して画面中央へ移動 |
| 最大化 (`maximize`) | `Ctrl+Alt+Enter` | ウィンドウを最大化 |

---

## 設定の変更方法 (`config.toml`)

設定ファイルは以下の優先順位で読み込まれます。

1. `win-rect.exe` と同じフォルダの `config.toml`
2. `%APPDATA%\win-rect\config.toml`（実行フォルダに書き込み権限がない場合の自動生成先）

### 設定例

```toml
[gap]
outer = 8  # モニター外周の余白 (px)
inner = 8  # ウィンドウ間の余白 (px)

[hotkeys]
left_half = "Win+Alt+Left"
maximize  = "" # 空文字 "" にすると無効化
```

* **利用可能な修飾キー**: `Ctrl` (`Control`), `Alt`, `Shift`, `Win` (`Super`, `Meta`)
* **利用可能な主なキー**: `Left`, `Right`, `Up`, `Down`, `Enter`, `Space`, `Tab`, `Esc`, `Backspace`, `Delete`, `Insert`, `Home`, `End`, `PageUp`, `PageDown`, `A`–`Z`, `0`–`9`, `F1`–`F24`, 各種記号キー
* **設定の反映**: トレイアイコンを右クリックして **`Reload Config`** を選択すると再起動なしで反映されます（**`Open config.toml`** から直接編集画面を開くこともできます）。

---

## トレイメニュー

タスクトレイのアイコンを右クリックすると以下のメニューが表示されます。

* **Reload Config**: `config.toml` を再読み込みしてホットキーを再登録
* **Open config.toml**: 既定のテキストエディタで `config.toml` を開く
* **Exit**: `win-rect` を終了

---

## トラブルシューティング

* **起動時・リロード時にホットキー登録失敗の警告が出る**
  * 他アプリや Intel グラフィックスの画面回転ショートカット（`Ctrl+Alt+Left/Right` 等）と競合している可能性があります。`config.toml` で該当キーを別の組み合わせに変更して `Reload Config` を実行してください。
* **設定ファイル読み込みエラーが出る**
  * キー名のスペルミスや不正なキー文字列を検出するとエラーダイアログが表示されます。`[gap]` と `[hotkeys]` のキー名を確認してください。
* **一部のウィンドウ（タスクマネージャーや管理者権限のターミナル等）が動かない**
  * Windows の UIPI（権限分離）により、通常権限で起動した `win-rect.exe` からは管理者権限のウィンドウを操作できません。必要な場合は `win-rect.exe` を管理者として実行してください。

---

## 配布・リリース

* **単一バイナリ化**: [.cargo/config.toml](.cargo/config.toml) で `+crt-static` を指定しているため、MSVC ビルド時にも `vcruntime140.dll` への外部依存がない単体 `win-rect.exe` が生成されます。
* **GitHub Actions 自動リリース**: [.github/workflows/release.yml](.github/workflows/release.yml) により、`v*` 形式のタグ（例: `v0.1.1`）を push すると `windows-latest` 上でテスト・リリースビルド・ZIP パッケージ化（`win-rect.exe` / `config.toml` / `README.md` + `.sha256`）が自動実行され、GitHub Releases への公開と `main` ブランチの [bucket/win-rect.json](bucket/win-rect.json) 更新が行われます。

