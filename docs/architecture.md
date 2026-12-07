# アーキテクチャ・内部設計

本書は `sysneko` のモジュール構成、スレッドモデル、メトリクス収集、および UI／トレイアイコン描画の設計をまとめたドキュメントです。

主要な技術選定の背景とトレードオフについては [設計判断記録（ADR）](decisions/README.md) を参照してください。

---

## 1. レイヤー分離（プラットフォーム非依存コアと Windows 実装）

`sysneko` はライブラリクレート（`src/lib.rs`）とバイナリクレート（`src/main.rs`）の二層に分かれており、ロジック・レンダリング・フォーマッタを Win32 API 呼び出しから分離しています。

```mermaid
flowchart TB
    subgraph Core["プラットフォーム非依存コア (src/lib.rs)"]
        format["format.rs\nバイト数・速度・温度整形"]
        theme["theme.rs\nLight/Dark パレット・負荷色判定"]
        icon["icon.rs\n16x16 猫スプライト & 円弧ゲージ RGBA 生成"]
        metrics_core["metrics/mod.rs\nSystemSnapshot・移動平均バッファ・ツールチップ"]
    end

    subgraph Win["Windows ネイティブ層 (#[cfg(windows)])"]
        main["main.rs\nDPI V2 設定・Named Mutex・起動制御"]
        collectors["metrics/windows/\nバックグラウンド収集スレッド・PDH / IPHelper / Win32"]
        ui_tray["ui/tray.rs\nShell_NotifyIconW・HICON キャッシュ・コンテキストメニュー"]
        ui_widget["ui/widget.rs\nGDI ダブルバッファ描画・ウィンドウ管理・メッセージループ"]
    end

    main --> ui_widget
    ui_widget --> ui_tray
    ui_widget --> collectors
    collectors --> metrics_core
    ui_tray --> icon
    ui_tray --> theme
    ui_widget --> theme
    ui_widget --> format
    ui_widget --> metrics_core
```

この分離により、Linux 環境上でも `cargo test` でコアモジュール（移動平均計算、ツールチップ 127 文字切り詰め、アニメーション間隔計算、RGBA レンダリング、RGB → `COLORREF` 変換など）のユニットテストと doc-test を実行できます。

---

## 2. スレッドモデルとメッセージフロー

UI の応答性を維持するため、メトリクス収集は独立したバックグラウンドスレッドで行い、UI スレッドへは Win32 カスタムメッセージ（`PostMessageW`）で非同期通知します。

```mermaid
sequenceDiagram
    participant Collector as バックグラウンド収集スレッド<br/>(CollectorHandle)
    participant Shared as 共有状態<br/>Arc&lt;Mutex&lt;SystemSnapshot&gt;&gt;
    participant UI as メイン / UI スレッド<br/>(Win32 メッセージループ)
    participant Shell as Windows タスクバー<br/>(Shell_NotifyIconW)

    loop 1秒周期（終了時は 100ms 刻みで中断）
        Collector->>Collector: CPU / GPU / Memory / Network 更新<br/>(2秒周期: Temp / 5秒周期: Storage)
        Collector->>Shared: 最新スナップショットを書き込み
        Collector->>UI: PostMessageW(WM_APP_METRICS_UPDATED)
    end

    UI->>Shared: スナップショット読み取り
    UI->>UI: CPU 負荷に応じて TIMER_ANIMATION 間隔を再設定<br/>(420ms 〜 25ms)
    UI->>Shell: トレイアイコン・ツールチップ更新 (NIM_MODIFY)
    UI->>UI: ウィジェット表示中なら InvalidateRect で再描画

    loop TIMER_ANIMATION 発火ごと
        UI->>Shell: キャッシュ済み HICON をフレーム切替 (set_cat_frame)
    end
```

### UI スレッドが処理する主なイベント

| イベント / 定数 | 役割 |
|---|---|
| `WM_APP_TRAY_EVENT` (`WM_APP + 1`) | トレイアイコンの左クリック（ウィジェット開閉）・右クリック（コンテキストメニュー表示） |
| `WM_APP_METRICS_UPDATED` (`WM_APP + 2`) | バックグラウンド収集完了の通知。トレイ・ウィジェット表示とアニメーション速度を更新 |
| `TIMER_ANIMATION` (`1`) | 猫アニメーションのフレーム送りタイマー |
| `WM_SETTINGCHANGE` | Windows テーマ変更の検知。Light / Dark パレットとトレイアイコンを再適用 |
| `TaskbarCreated` | `explorer.exe` 再起動時に Windows がブロードキャストするメッセージ。トレイアイコンを自動再登録 |

### シャットダウン設計

- `CollectorHandle` は `Drop` 実装を持ち、アプリ終了時に `AtomicBool` の停止フラグを立ててスレッドを `join()` します。
- 収集スレッドの 1 秒待機は `100ms × 10` に分割されており、終了要求から最大 100ms 以内に停止します。

---

## 3. メトリクス収集設計

`src/metrics/windows/` の各コレクタは、収集コストに応じて更新間隔を分けて実行されます。

| メトリクス | モジュール | 更新周期 | 使用 API / カウンター | 補完・平滑化仕様 |
|---|---|---|---|---|
| **CPU** | `cpu.rs` | 1秒 | PDH `\Processor Information(_Total)\...`（失敗時は `\Processor(_Total)\...`） | PDH 取得失敗時は `GetSystemTimes` 差分計算へフォールバック。`RollingCpuBuffer`（直近 5 サンプル）で移動平均を算出 |
| **GPU (3D)** | `gpu.rs` | 1秒 | PDH `\GPU Engine(*engtype_3D*)\Utilization Percentage` | `RollingGpuBuffer`（直近 5 サンプル）で平均の平均・最大値のピークを集計。30 tick ごとに PDH クエリを再初期化 |
| **メモリ** | `memory.rs` | 1秒 | `GlobalMemoryStatusEx` | 物理メモリ使用率・合計／使用中／利用可能バイト数を取得 |
| **ネットワーク** | `network.rs` | 1秒 | `GetIfTable2`（IP Helper API） | `IfOperStatusUp` の物理 NIC のみ集計（ループバック・トンネル、および説明に `vpn` / `tap` / `virtual` / `tun` / `loopback` を含む仮想アダプターを除外）。前回取得との経過時間から bytes/sec を算出 |
| **温度** | `temperature.rs` | 2秒 | PDH `\Thermal Zone Information(*)\Temperature` | ケルビンから摂氏へ変換（`-50°C 〜 150°C` の範囲外は除外）。30 tick ごとに PDH クエリを再初期化 |
| **ストレージ** | `storage.rs` | 5秒 | `GetLogicalDrives` + `GetDriveTypeW` + `GetDiskFreeSpaceExW` | 固定ドライブ（`DRIVE_FIXED`）のみを列挙し容量・使用率を算出 |

- **PDH RAII ラッパー（`pdh.rs`）**: `PdhQuery` が `Drop` で確実に `PdhCloseQuery` を呼び出し、ハンドルリークを防ぎます。ロケール非依存の英語カウンター（`PdhAddEnglishCounterW`）を使用しています。
- **ツールチップ生成（`SystemSnapshot::tooltip_text`）**: `NOTIFYICONDATAW.szTip` の上限に合わせ、マルチバイト文字境界を壊さずに最大 127 文字に切り詰めます。

---

## 4. UI・描画・アイコンキャッシュ設計

### 8 ビット茶トラ猫アニメーションと `HICON` キャッシュ

- `src/icon.rs` は `16×16` グリッド・6 フレームの文字マップ（`CAT_SPRITES`）を 2 倍拡大し、`32×32` RGBA バッファへ純粋 Rust でレンダリングします。
- CPU 使用率に応じた `LoadTier`（`Normal < 70%` / `High 70%..90%` / `Critical >= 90%`）により、首輪カラーと高負荷時の星・スピードドット演出を切り替えます。
- アニメーション間隔は `calculate_animation_interval_ms` で算出されます（アイドル時 `420ms` 〜 100% 負荷時 `25ms`）。
- `src/ui/tray.rs` は現在の `LoadTier` に対応する 6 フレーム分の `HICON` を事前生成してキャッシュし、`set_cat_frame` ではキャッシュ済みハンドルを `Shell_NotifyIconW(NIM_MODIFY)` へ渡すだけでゼロアロケーション切替を行います。`LoadTier` 変化時のみ既存 `HICON` を `DestroyIcon` で解放し再生成します。

### ポップアップウィジェットとネイティブ統合

- **GDI ダブルバッファ描画（`src/ui/widget.rs`）**: オフスクリーンビットマップへ描画してから一括転送することでちらつきを防止しています。
- **DPI・ウィンドウ装飾**: 起動時に `SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2)` を呼び出し、Windows 11 では `DWMWCP_ROUND` による角丸ウィンドウを適用します。
- **テーマ自動追従（`src/theme.rs`）**: レジストリ `HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize` の `SystemUsesLightTheme`（タスクバー用）と `AppsUseLightTheme`（ウィジェット用）を参照し、Light / Dark パレットを切り替えます。
- **多重起動防止（`src/main.rs`）**: Named Mutex `_SYSNEKO_WIDGET_MUTEX` を取得し、`ERROR_ALREADY_EXISTS` なら即座に終了します。

---

## 5. モジュール一覧と責務

| パス | 責務 |
|---|---|
| `src/lib.rs` | プラットフォーム非依存モジュールの公開エントリポイント |
| `src/main.rs` | Windows エントリポイント（`windows_subsystem = "windows"`、DPI 設定、Named Mutex、アプリ起動） |
| `src/format.rs` | バイト数・通信速度・温度の人間可読フォーマッタ |
| `src/icon.rs` | 6 フレーム茶トラ猫スプライト＆円弧ゲージの RGBA レンダラー、`LoadTier`・アニメーション間隔計算 |
| `src/theme.rs` | Light / Dark カラーパレット、`Rgb::to_colorref`、Windows レジストリテーマ取得 |
| `src/metrics/mod.rs` | メトリクス構造体（`SystemSnapshot` 等）、移動平均バッファ、ツールチップ生成 |
| `src/metrics/windows/mod.rs` | `CollectorHandle`（バックグラウンド収集スレッドのライフサイクル管理） |
| `src/metrics/windows/pdh.rs` | PDH クエリの RAII ラッパー（単一値・配列取得） |
| `src/metrics/windows/{cpu,gpu,memory,temperature,storage,network}.rs` | 各システムメトリクスの Windows ネイティブ収集実装 |
| `src/ui/mod.rs` | カスタムウィンドウメッセージ・タイマー ID・メニューコマンド ID 定義 |
| `src/ui/tray.rs` | `Shell_NotifyIconW` 操作、`HICON` キャッシュ管理、右クリックコンテキストメニュー |
| `src/ui/widget.rs` | ポップアップウィンドウ生成・配置・GDI 描画・メッセージループ |
