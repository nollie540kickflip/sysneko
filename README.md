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

## Windows への配置・セットアップ

`sysneko.exe` は外部 DLL やランタイムを必要としない単一バイナリ（約 340 KB）です。インストーラは不要で、任意のディレクトリに配置してそのまま起動できます。

### おすすめの配置先

| 用途 | 推奨パス | 管理者権限 |
|---|---|---|
| **自分のユーザーのみで使う（推奨）** | `%LOCALAPPDATA%\Programs\sysneko\sysneko.exe` | 不要 |
| 自作の単一 `.exe` をまとめて管理する | `%LOCALAPPDATA%\bin\sysneko.exe` または `%USERPROFILE%\bin\sysneko.exe` | 不要 |
| PC 内の全ユーザーで共有する | `C:\Program Files\sysneko\sysneko.exe` | 必要（UAC） |

> [!TIP]
> ユーザー単位の標準配置先（`C:\Users\<ユーザー名>\AppData\Local\Programs\sysneko\sysneko.exe`）にしておくと、バイナリの上書き更新時に UAC プロンプトが出ず管理が簡単です。

### サインイン時の自動起動設定

1. 上記の配置先に `sysneko.exe` を置く。
2. `Win + R` を押し、`shell:startup` と入力して Enter（スタートアップフォルダが開く）。
3. `sysneko.exe` の **ショートカット** をスタートアップフォルダ内に作成する。

本体ではなくショートカットを置くことで、`sysneko.exe` を新しいビルドに差し替えるだけで自動起動先もそのまま更新されます。

### 避けたほうがよい配置先

- **OneDrive 同期フォルダ配下**: 実行中の `.exe` が同期ロックと競合しやすい。
- **デスクトップ / ダウンロード**: 誤削除や整理時にスタートアップのショートカットが切れやすい。
- **`C:\Windows` / `C:\Windows\System32`**: OS 管理領域のため非推奨。

## 操作方法

- **トレイアイコンにホバー**: CPU・GPU・メモリ・温度（またはネットワーク）のサマリーツールチップを表示
- **トレイアイコンを左クリック**: ステータスウィジェットの表示／非表示を切替
- **トレイアイコンを右クリック**: コンテキストメニュー表示（ウィジェット開閉・ピン留め・猫アニメーション切替・終了）
- **ウィジェット右上の `PIN` ボタン**: フォーカスが外れても閉じない常時表示モードを切替

## ビルド・テスト方法

### コマンド一覧

| コマンド | 用途 |
|---|---|
| `cargo test` | ユニットテスト & Doc-test（Linux / Windows 共通） |
| `cargo clippy --all-targets --locked -- -D warnings` | ホスト環境向け厳格 Clippy チェック |
| `cargo clippy --target x86_64-pc-windows-gnu --locked -- -D warnings` | Windows ターゲット向け厳格 Clippy チェック |
| `cargo build --release --target x86_64-pc-windows-gnu` | Linux からの Windows 向けリリースビルド |
| `cargo build --release` | Windows 環境でのネイティブリリースビルド |

### Linux からのクロスコンパイル

前提ツール：`rustup target add x86_64-pc-windows-gnu` および `x86_64-w64-mingw32-gcc`（MinGW-w64）。リンカ設定は `.cargo/config.toml` に定義済みです。

```bash
cargo build --release --target x86_64-pc-windows-gnu
```

生成物：`target/x86_64-pc-windows-gnu/release/sysneko.exe`（単一実行ファイル・約 340 KB）

### Windows 環境でのネイティブビルド

```powershell
cargo build --release
```

生成物：`target\release\sysneko.exe`

## トラブルシューティング・既知の仕様

- **温度が表示されない**: PDH の `\Thermal Zone Information(*)\Temperature` を参照しています。ACPI Thermal Zone を公開していないマザーボードや仮想マシン環境では取得できず、表示が省略されます（異常ではありません）。
- **GPU 使用率が表示されない**: PDH の `\GPU Engine(*engtype_3D*)\Utilization Percentage` を参照しています。WDDM 2.0 非対応環境やリモートデスクトップ／仮想 GPU 環境では取得できない場合があります。
- **2重起動しても何も起きない**: Named Mutex（`_SYSNEKO_WIDGET_MUTEX`）により単一インスタンスを保証しています。すでにタスクバー通知領域（隠れているインジケーター内を含む）に常駐していないか確認してください。
- **エクスプローラー再起動後のトレイアイコン**: `TaskbarCreated` メッセージを監視し、エクスプローラー再起動時にトレイアイコンを自動で再登録します。
- **ネットワーク速度に VPN や仮想 NIC が含まれない**: 物理 NIC の実トラフィックを集計するため、ループバック・トンネルおよび説明に `vpn` / `tap` / `virtual` / `tun` / `loopback` を含むアダプターは除外しています。

## ディレクトリ構成

```text
.
├── .cargo/config.toml   # x86_64-pc-windows-gnu リンカ設定
├── Cargo.toml           # 依存設定・strict Clippy lint・サイズ最適化設定
├── docs/                # アーキテクチャ解説・ADR
│   ├── architecture.md  # 内部構造・スレッドモデル・メトリクス収集・描画設計
│   └── decisions/       # Architecture Decision Records (ADR)
└── src/
    ├── lib.rs           # プラットフォーム非依存コア（format / icon / metrics / theme）
    ├── main.rs          # Windows エントリポイント（DPI / Mutex / メッセージループ）
    ├── metrics/windows/ # Windows ネイティブメトリクス収集（PDH / IPHelper / Win32）
    └── ui/              # トレイアイコン管理・ポップアップウィジェット描画
```

## ドキュメント

- [アーキテクチャ・内部設計](docs/architecture.md) — レイヤー分離、スレッドモデル、メトリクス収集、アイコンキャッシュと描画設計
- [設計判断記録（ADR）](docs/decisions/README.md) — 主要な技術選定とその背景・トレードオフ
