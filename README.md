# sysneko

Rust + Win32 ネイティブ API で実装された、軽量・単一実行ファイル（`.exe`）の Windows システムステータスウィジェットです。
タスクバー通知領域に常駐する **8 ビット風カラフル茶トラ猫** が CPU 使用率に応じて走る速度を変え、左クリックでシステム詳細ポップアップウィジェットを開閉できます。

## 主な機能

- **8 ビット風カラフル茶トラ猫アニメーション（6 フレーム）**
  - CPU 使用率に応じてフレーム間隔が動的に変化（アイドル時 `420ms` 〜 高負荷時 `25ms`）。
  - CPU 負荷ティア（通常 `< 70%` / 高負荷 `70%〜90%` / 危険 `90%+`）に応じて首輪カラーが変化し、高負荷時は 8 ビットの星・スピードドット演出を表示。
  - 右クリックメニューから「猫アニメーション」と「数値リングゲージ」をいつでも切替可能。
- **クリックで開閉する小型ステータスウィジェット**
  - CPU（Total / User / Kernel / Idle）
  - GPU 3D エンジン（Average / Peak）
  - メモリ（使用率・Used / Total / Free）
  - 温度（Thermal Zone の Maximum / Average °C）
  - ストレージ（全固定ドライブの使用率・Used / Total / Free）
  - ネットワーク（アクティブ物理 NIC の送受信速度）
  - 右上の `PIN` ボタンまたは右クリックメニューで「ピン留め（常時表示）」に対応。
- **Windows ネイティブ統合**
  - Windows のライト／ダークテーマ自動追従（`SystemUsesLightTheme` / `AppsUseLightTheme` ＋ `WM_SETTINGCHANGE`）。
  - Windows 11 角丸ウィンドウ（`DWMWCP_ROUND`）・Per-Monitor DPI V2 対応・GDI ダブルバッファ描画。
  - Named Mutex（`_SYSNEKO_WIDGET_MUTEX`）による多重起動防止、タスクバー再起動（`TaskbarCreated`）時の自動再登録。

## ディレクトリ構成

```text
.
├── .cargo/config.toml              # x86_64-pc-windows-gnu リンカ設定
├── Cargo.toml                      # 依存設定・strict Clippy lint・サイズ最適化設定
└── src/
    ├── lib.rs                      # プラットフォーム非依存コアライブラリ
    ├── main.rs                     # Windows エントリポイント（DPI / Mutex / メッセージループ）
    ├── format.rs                   # バイト数・通信速度・温度フォーマッタ
    ├── icon.rs                     # 8ビット茶トラ猫（6フレーム）＆円弧ゲージ RGBA レンダラー
    ├── theme.rs                    # Light/Dark パレット＆Windows レジストリテーマ取得
    ├── metrics/
    │   ├── mod.rs                  # スナップショット構造体・移動平均バッファ・ツールチップ生成
    │   └── windows/                # Windows ネイティブメトリクス収集（PDH / IPHelper / Win32）
    │       ├── mod.rs              # バックグラウンド収集スレッド（1秒周期）
    │       ├── pdh.rs              # PDH クエリ RAII ラッパー
    │       ├── cpu.rs              # PDH Processor Information + GetSystemTimes フォールバック
    │       ├── gpu.rs              # PDH GPU Engine (engtype_3D)
    │       ├── memory.rs           # GlobalMemoryStatusEx
    │       ├── temperature.rs      # PDH Thermal Zone Information
    │       ├── storage.rs          # GetLogicalDrives + GetDiskFreeSpaceExW
    │       └── network.rs          # GetIfTable2 差分計算
    └── ui/
        ├── mod.rs                  # カスタムメッセージ・タイマー・コマンド ID
        ├── tray.rs                 # Shell_NotifyIconW・LoadTier 別 HICON キャッシュ・メニュー
        └── widget.rs               # ポップアップステータスウィジェット描画＆イベント処理
```

## ビルド・テスト方法

### 1. ユニットテスト & Doc-test（Linux / Windows 共通）

```bash
cargo test
```

### 2. Lint チェック（厳格 Clippy）

```bash
cargo clippy --all-targets --locked -- -D warnings
cargo clippy --target x86_64-pc-windows-gnu --locked -- -D warnings
```

### 3. Windows 向けリリースビルド（Linux からのクロスコンパイル）

前提ツール：`rustup target add x86_64-pc-windows-gnu` および `x86_64-w64-mingw32-gcc`（MinGW-w64）

```bash
cargo build --release --target x86_64-pc-windows-gnu
```

生成物：`target/x86_64-pc-windows-gnu/release/sysneko.exe`（単一実行ファイル・約 340 KB）

### 4. Windows 環境でのネイティブビルド

```powershell
cargo build --release
```

## 操作方法

- **トレイアイコンにホバー**: CPU・GPU・メモリ・温度などのサマリーツールチップを表示
- **トレイアイコンを左クリック**: ステータスウィジェットの表示／非表示を切替
- **トレイアイコンを右クリック**: コンテキストメニュー表示（ウィジェット開閉・ピン留め・猫アニメーション切替・終了）
- **ウィジェット右上の `PIN` ボタン**: フォーカスが外れても閉じない常時表示モードを切替
