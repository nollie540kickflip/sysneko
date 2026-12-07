# Architecture Decision Records (ADR)

本ディレクトリでは、`sysneko` における主要な技術選定・アーキテクチャ上の意思決定とその背景・トレードオフを記録します。

## 一覧

| ID | タイトル | ステータス | 日付 |
|---|---|---|---|
| [ADR-001](0001-win32-native-api-over-gui-frameworks.md) | GUI フレームワークではなく Rust + Win32 ネイティブ API を採用する | Accepted | 2026-12-07 |
| [ADR-002](0002-pure-rust-rgba-renderer-and-hicon-caching.md) | Pure-Rust RGBA レンダリングと LoadTier 別 HICON キャッシュを採用する | Accepted | 2026-12-07 |
| [ADR-003](0003-pdh-english-counters-and-fallback-strategy.md) | PDH 英語カウンター＋フォールバックを専用スレッドで収集する | Accepted | 2026-12-07 |

## ステータス定義

- **Proposed**: 提案・検討中
- **Accepted**: 採用済み（現行実装に反映）
- **Superseded**: 後続の ADR によって置き換え済み
- **Deprecated**: 非推奨・廃止
