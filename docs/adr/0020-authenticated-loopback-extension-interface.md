# 확장 프로그램은 인증된 로컬 HTTP로 앱과 연결한다

**Scope** — The authenticated loopback contract applies to both clients. The [Slint listener](../../_tools/app/scripts/perf/gallery/README.md#pc-sync-and-companion) supports the paired Companion connection. The original Tauri example below predates Slint and the separate [cloud route](../agents/cloud-capture.md).

Chromium 확장 프로그램은 Tauri 앱이 실행 중일 때만 열리는 `127.0.0.1` HTTP 인터페이스를 통해 분류 목록을 조회하고 수집 요청을 전달한다. 설치별 비밀 키로 요청을 인증하고 외부 네트워크에는 바인딩하지 않으며, 앱이 꺼져 있으면 즉시 실행 안내를 표시한다. 별도 Python Native Host와 브라우저 Native Messaging 등록을 다시 만들지 않고 확장 프로그램과 Rust 수집 모듈 사이의 인터페이스를 작게 유지하기 위한 결정이다.
