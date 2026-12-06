# win-rect 設計書

## 1. 概要と設計方針

`win-rect` は、Windows 向けの軽量・常駐型ウィンドウタイリングユーティリティです。
ホットキーによってアクティブウィンドウを 2 分割・3 分割（1/3・2/3）・9 対 1 分割（9/10・1/10）・中央配置・最大化に素早く配置し、Windows 10/11 特有の DWM（Desktop Window Manager）透明枠を補正して画面端・ウィンドウ間のギャップを 1px 単位で正確に揃えます。

### 技術スタックと主要方針

| 項目 | 方針・採用技術 |
| :--- | :--- |
| 言語 / Edition | Rust (2021 edition) |
| Win32 バインディング | `windows` v0.58（必要最小限の feature のみ有効化） |
| 設定パーサー | `serde` v1.0 (`derive`) + `toml` v0.8 |
| GUI / トレイ | 外部 GUI クレートを使わず Win32 API（`Shell_NotifyIconW` / `CreatePopupMenu`）を直接利用 |
| バックグラウンド実行 | リリースビルド時は `#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]` によりコンソール非表示 |
| 高 DPI 対応 | 起動直後に `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` を呼び出し、マルチモニター・スケーリング環境でも物理ピクセル単位で計算 |
| 二重起動防止 | 名前付きミューテックス `Local\win-rect-single-instance` により単一インスタンスを保証 |
| リリース最適化 | `opt-level = "z"`, `lto = true`, `codegen-units = 1`, `strip = true` |

---

## 2. ディレクトリ・モジュール構成

```text
win-rect/
├── Cargo.toml           # クレート定義・windows feature 設定・リリース最適化
├── config.toml          # デフォルト設定ファイル（バイナリに組み込み & 初回自動生成元）
├── docs/
│   └── design.md        # 本設計書
└── src/
    ├── main.rs          # エントリポイント、DPI/Mutex初期化、メッセージループ、WndProc
    ├── config.rs        # config.toml の探索・生成・厳格パース・仮想キー変換
    ├── hotkey.rs        # RegisterHotKey / UnregisterHotKey と ID⇔Action 管理
    ├── layout.rs        # 作業領域と Gap から目標矩形を算出する純粋ロジック
    ├── window.rs        # 対象ウィンドウ検証、最大化解除、DWM枠補正、SetWindowPos実行
    └── tray.rs          # タスクトレイアイコン制御と右クリックメニュー
```

### モジュール依存関係

```mermaid
flowchart TD
    main["main.rs<br/>(AppState / WndProc / Message Loop)"]
    config["config.rs<br/>(AppConfig / parse_hotkey)"]
    hotkey["hotkey.rs<br/>(HotkeyManager)"]
    layout["layout.rs<br/>(Action / Rect / GapConfig)"]
    window["window.rs<br/>(apply_action)"]
    tray["tray.rs<br/>(TrayIcon / Context Menu)"]

    main --> config
    main --> hotkey
    main --> tray
    main --> window
    config --> layout
    hotkey --> config
    hotkey --> layout
    window --> layout
```

---

## 3. 設定ファイル仕様とパース (`config.rs`)

### 3.1 設定ファイルの探索・初期生成優先順位

`resolve_or_create_config_path()` は以下の順で `config.toml` を解決します。

1. 実行ファイルと同階層の `<exe_dir>/config.toml` が存在すればそれを使用
2. `%APPDATA%\win-rect\config.toml` が存在すればそれを使用
3. いずれも存在しない場合、バイナリ組み込みのデフォルト設定（`include_str!("../config.toml")`）を `<exe_dir>/config.toml` へ書き出す（書き込み不可時は `%APPDATA%\win-rect\config.toml` へ書き出す）
4. 書き出しにも失敗した場合は組み込みデフォルト設定をメモリ上でそのまま適用

### 3.2 `config.toml` スキーマ

```toml
[gap]
outer = 0  # モニター外周の余白 (px)
inner = 0  # ウィンドウ間の余白 (px)

[hotkeys]
# 2分割
left_half         = "Ctrl+Alt+Left"
right_half        = "Ctrl+Alt+Right"

# 3分割 (1/3)
left_third        = "Ctrl+Alt+D"
center_third      = "Ctrl+Alt+F"
right_third       = "Ctrl+Alt+G"

# 3分割 (2/3)
left_two_thirds   = "Ctrl+Alt+E"
right_two_thirds  = "Ctrl+Alt+T"

# 9対1分割 (9/10・1/10)
left_nine_tenths  = "Ctrl+Alt+W"
right_nine_tenths = "Ctrl+Alt+Y"
left_tenth        = "Ctrl+Alt+S"
right_tenth       = "Ctrl+Alt+H"

# その他
center            = "Ctrl+Alt+C"
maximize          = "Ctrl+Alt+Enter" # 空文字 "" で無効化可能
```

* `RawConfig` / `RawGap` / `RawHotkeys` には `#[serde(deny_unknown_fields)]` を付与しており、キー名やセクション名のタイプミスはエラーとして起動時・リロード時にダイアログ通知します。
* ホットキー文字列に空文字 `""`（または空白のみ）を指定した場合、または該当キー行を省略した場合は、そのアクションのホットキー登録を行いません（無効化）。

### 3.3 ホットキー文字列パーサー (`parse_hotkey`)

`+` 区切り・大文字小文字不問で修飾キーと仮想キー（`HotkeyBinding { modifiers: u32, vk: u32 }`）へ変換します。

* **修飾キー**:
  * `Ctrl` / `Control` (`MOD_CONTROL = 0x0002`)
  * `Alt` (`MOD_ALT = 0x0001`)
  * `Shift` (`MOD_SHIFT = 0x0004`)
  * `Win` / `Super` / `Meta` (`MOD_WIN = 0x0008`)
* **主な対応仮想キー**:
  * 方向キー: `Left`, `Up`, `Right`, `Down`
  * 制御キー: `Enter` / `Return`, `Space`, `Tab`, `Esc` / `Escape`, `Backspace` / `BS`, `Delete` / `Del`, `Insert` / `Ins`, `Home`, `End`, `PageUp` / `PgUp`, `PageDown` / `PgDn`
  * 英数字: `A`〜`Z`, `0`〜`9`
  * ファンクションキー: `F1`〜`F24`
  * OEM 記号キー: `;` (`semicolon`), `=` (`equal`/`plus`), `,` (`comma`), `-` (`minus`), `.` (`period`), `/` (`slash`), `` ` `` (`grave`), `[` (`lbracket`), `\` (`backslash`), `]` (`rbracket`), `'` (`quote`)

---

## 4. レイアウト計算ロジック (`layout.rs`)

`layout.rs` は Win32 API に一切依存しない純粋な計算モジュールです。

### 4.1 データ型

```rust
pub enum Action {
    LeftHalf,
    RightHalf,
    LeftThird,
    CenterThird,
    RightThird,
    LeftTwoThirds,
    RightTwoThirds,
    LeftNineTenths,
    RightNineTenths,
    LeftTenth,
    RightTenth,
    Center,
    Maximize,
}

pub struct GapConfig { pub outer: i32, pub inner: i32 }
pub struct Rect { pub x: i32, pub y: i32, pub width: i32, pub height: i32 }
```

### 4.2 `calculate_target_rect` の算出規則

負のギャップ値は `.max(0)` で 0 に丸め、有効領域を以下で算出します。

* `avail_x = work_area.x + outer`
* `avail_y = work_area.y + outer`
* `avail_w = (work_area.width - 2 * outer).max(1)`
* `avail_h = (work_area.height - 2 * outer).max(1)`

各アクションの目標矩形は以下の通りです（`Maximize` は `None` を返し、`window.rs` 側で `SW_MAXIMIZE` を実行します）。

| Action | X 座標 | 幅 (`width`) | Y / 高さ |
| :--- | :--- | :--- | :--- |
| `LeftHalf` | `avail_x` | `half_w = (avail_w - inner) / 2` | `avail_y` / `avail_h` |
| `RightHalf` | `avail_x + half_w + inner` | `avail_w - half_w - inner` | `avail_y` / `avail_h` |
| `LeftThird` | `avail_x` | `col_w = (avail_w - 2 * inner) / 3` | `avail_y` / `avail_h` |
| `CenterThird` | `avail_x + col_w + inner` | `col_w` | `avail_y` / `avail_h` |
| `RightThird` | `avail_x + 2 * (col_w + inner)` | `avail_w - 2 * (col_w + inner)` | `avail_y` / `avail_h` |
| `LeftTwoThirds` | `avail_x` | `2 * col_w + inner` | `avail_y` / `avail_h` |
| `RightTwoThirds` | `avail_x + col_w + inner` | `avail_w - col_w - inner` | `avail_y` / `avail_h` |
| `LeftNineTenths` | `avail_x` | `nine_w = (avail_w - inner) * 9 / 10` | `avail_y` / `avail_h` |
| `RightTenth` | `avail_x + nine_w + inner` | `avail_w - nine_w - inner` | `avail_y` / `avail_h` |
| `LeftTenth` | `avail_x` | `tenth_w = (avail_w - inner) / 10` | `avail_y` / `avail_h` |
| `RightNineTenths` | `avail_x + tenth_w + inner` | `avail_w - tenth_w - inner` | `avail_y` / `avail_h` |
| `Center` | `work_area.x + (work_area.width - win_w) / 2` | `win_w`（現在の見た目幅） | `work_area.y + (work_area.height - win_h) / 2` / `win_h` |

* 整数除算で発生する余り（1〜2px の端数）は右端側（`RightHalf`, `RightThird`, `RightTwoThirds`, `RightTenth`, `RightNineTenths`）に吸収するため、右端のウィンドウが `avail_x + avail_w` にぴったり揃い、隣接ウィンドウ同士も `inner` 分だけ正確に離れます。

---

## 5. ウィンドウ操作アルゴリズム (`window.rs`)

ホットキー押下時（`WM_HOTKEY`）に `apply_action(action, gap)` が以下のフローで実行されます。

```mermaid
flowchart TD
    S1["1. GetForegroundWindow &amp; 対象検証<br/>(Visible / 非最小化 / 非ハング / 除外クラス外 / 非Child / Style確認)"]
    S2{"2. Action == Maximize?"}
    MAX["ShowWindow(hwnd, SW_MAXIMIZE)"]
    S3A["3a. MonitorFromWindow &amp; GetMonitorInfoW<br/>(SW_RESTORE 前に現在モニターの rcWork を確定)"]
    S3B{"IsZoomed == true?"}
    RESTORE["ShowWindow(hwnd, SW_RESTORE)"]
    S3C["3b. GetWindowRect &amp; DwmGetWindowAttribute<br/>(DWMWA_EXTENDED_FRAME_BOUNDS)"]
    S4["4. calculate_target_rect<br/>(見た目基準の目標座標を算出)"]
    S5["5. DWM 見えない枠の差分を計算し<br/>SetWindowPos で配置反映"]

    S1 -->|対象外| END["終了"]
    S1 -->|有効| S2
    S2 -->|Yes| MAX --> END
    S2 -->|No| S3A --> S3B
    S3B -->|Yes| RESTORE --> S3C
    S3B -->|No| S3C
    S3C --> S4 --> S5 --> END
```

### 各ステップの重要設計ポイント

1. **対象ウィンドウの安全検証 (`is_manageable_window`)**
   * `IsWindowVisible` が偽、または `IsIconic`（最小化中）・`IsHungAppWindow`（応答なし）の場合は操作せず終了します（ハング中の別プロセスに同期 API を投げて `win-rect` が巻き添え停止するのを防止）。
   * デスクトップ・タスクバー・システム UI（`Progman`, `WorkerW`, `Shell_TrayWnd`, `Shell_SecondaryTrayWnd`, `Windows.UI.Core.CoreWindow`）および `WS_CHILD` スタイルのウィンドウを除外します。
   * `Action::Maximize` は `WS_MAXIMIZEBOX`、`Action::Center` は移動のみのため全通常ウィンドウ許可、それ以外のタイリング操作は `WS_THICKFRAME`（リサイズ可能）を要求します。
2. **最大化解除前のモニター確定**
   * 最大化中のウィンドウを別モニターから移動してきた直後（例: `Win+Shift+→`）では、リストア後の保存座標が元のモニターに残っている場合があります。そのため `SW_RESTORE` を呼ぶ**前**に `MonitorFromWindow(..., MONITOR_DEFAULTTONEAREST)` で現在表示中のモニター作業領域 `rcWork` を確定します。
3. **DWM 見えない枠（Invisible Border）の補正**
   * `GetWindowRect`（論理矩形: `win_rect`）と `DwmGetWindowAttribute(DWMWA_EXTENDED_FRAME_BOUNDS)`（見た目上の矩形: `frame_rect`）の差分を計算します（DWM 取得失敗時は `frame_rect = win_rect` としてフォールバック）。
   * 補正量:
     * `border_left = frame_rect.left - win_rect.left`
     * `border_top = frame_rect.top - win_rect.top`
     * `border_right = win_rect.right - frame_rect.right`
     * `border_bottom = win_rect.bottom - frame_rect.bottom`
   * 目標矩形 `target` に対して `adj_x = target.x - border_left`, `adj_y = target.y - border_top`, `adj_w = target.width + border_left + border_right`, `adj_h = target.height + border_top + border_bottom` を算出し、`SetWindowPos(..., SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED)` で反映します。

---

## 6. ホットキー管理 (`hotkey.rs`)

* `HotkeyManager` は `HashMap<i32, Action>` で登録済みホットキー ID（`1` からの連番）を管理します。
* `register_all` はまず既存のホットキーをすべて `UnregisterHotKey` で解除した上で、設定された各バインディングに対して `MOD_NOREPEAT` を付与して `RegisterHotKey` を実行します。
* 他アプリケーションとショートカットが競合した場合でもプロセスを落とさず、失敗したアクション一覧を `Vec<String>` として返却し、起動時・設定リロード時に `MB_ICONWARNING` ダイアログでユーザーに通知します。

---

## 7. アプリケーションライフサイクル・トレイ制御 (`main.rs` / `tray.rs`)

### 7.1 `AppState` と再入安全性（Soundness）

Win32 のウィンドウプロシージャ（`wnd_proc`）内で `MessageBoxW` や `TrackPopupMenu` を呼び出すと、内部のモーダルメッセージループによって `wnd_proc` が再入（Re-enter）される可能性があります。
この際、関数全体で `&mut AppState` を保持すると Rust の可変参照エイリアシング規則違反（未定義動作）となるため、以下の設計を採用しています。

* `AppState` の可変状態（`config`, `hotkeys`, `tray`）をそれぞれ `RefCell` でラップし、`wnd_proc` では不変参照 `&AppState` として取得する。
* `show_context_menu`、`show_warning_dialog`、`show_error_dialog`、`window::apply_action` などの外部呼び出しを行う**前**に `RefCell` の借用スコープを必ず終了させる。

### 7.2 システムトレイとメッセージ処理

* **隠しウィンドウ方式**: メッセージ専用ウィンドウ（`HWND_MESSAGE`）にすると Explorer 再起動時のブロードキャスト通知が届かないため、非表示のトップレベルウィンドウ（`WS_VISIBLE` なし）として生成します。
* **タスクバー再作成対応**: `RegisterWindowMessageW(w!("TaskbarCreated"))` を保持し、`explorer.exe` 再起動時に `tray.readd()` でトレイアイコンを自動再登録します。
* **トレイ右クリックメニュー (`tray.rs`)**:
  * `Reload Config` (`ID_TRAY_RELOAD`): `config.toml` を再読み込みし、ホットキーを再登録
  * `Open config.toml` (`ID_TRAY_OPEN_CONFIG`): `ShellExecuteW` で関連付けられたエディタを起動
  * `Exit` (`ID_TRAY_EXIT`): `DestroyWindow` を呼び出し、`WM_DESTROY` でホットキー解除・トレイ削除・`PostQuitMessage(0)` を実行
* **メッセージループ終了判定**: `GetMessageW(...).0 > 0` で判定し、エラー戻り値 `-1` 時の無限ループを防止します。

---

## 8. テスト・ビルド方法および既知の制限事項

### 8.1 テスト・ビルドコマンド（Windows 環境）

```powershell
# ユニットテストの実行（layout::tests / config::tests）
cargo test

# リリースビルド（コンソール非表示・サイズ最適化）
cargo build --release
```

### 8.2 既知の制限事項

* **管理者権限ウィンドウの操作（UIPI）**: 通常ユーザー権限で `win-rect` を起動した場合、管理者権限で実行されているアプリのウィンドウには Windows の UIPI（User Interface Privilege Isolation）により `SetWindowPos` が効きません。管理者権限アプリも操作したい場合は `win-rect` 自体を管理者権限で起動する必要があります。
* **DPI が異なるモニター間での最大化解除**: 最大化状態から別モニターでリストアする際、復元処理に伴って対象アプリ側が DPI スケーリングでサイズを再計算するため、1〜数 px 程度の位置ズレが生じる場合があります。
* **既定ショートカットの競合環境**: 一部の Intel グラフィックスドライバ環境や特定のキーボード配列（AltGr）では `Ctrl+Alt+Left/Right` 等が予約されている場合がありますが、登録失敗時は警告ダイアログで通知されるため `config.toml` で別キーへ変更可能です。
