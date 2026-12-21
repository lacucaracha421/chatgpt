use super::*;
use crate::asset_actions::editing::editor;
use serde_json::Value;

fn reason(code: &Value) -> &'static str {
    match code.as_str().unwrap_or_default() {
        "credential_store_locked" => "비밀번호 보관함이 잠겨 동기화하지 못함",
        "credential_store_unavailable" => "비밀번호 보관함을 쓸 수 없어 동기화하지 못함",
        "credential_store_failed" => "비밀번호 보관함 오류로 동기화하지 못함",
        "credential_not_configured" => "서버 연결 키 없음 · 설정에서 입력",
        "unauthorized" => "서버가 연결 키를 거부함 · 설정에서 키 확인",
        "network" => "서버에 연결할 수 없음 · 자동 재시도",
        "timeout" => "서버 응답 없음 · 자동 재시도",
        "server" => "서버 오류로 동기화하지 못함 · 자동 재시도",
        "identity_or_integrity_conflict" => "서버 파일이 이 PC 파일과 맞지 않아 받지 못함",
        "assetTrashedBeforeUpload" => "업로드 전에 휴지통으로 옮김",
        "assetDeleted" => "이 PC에서 파일이 삭제됨",
        "assetPurged" => "파일을 영구 삭제함",
        "assetTombstoned" => "서버에서 영구 삭제됨",
        "assetNotFound" => "파일이 서버에 없음",
        "albumDeleted" => "앨범이 삭제됨",
        "albumNotFound" => "앨범이 삭제됨",
        "classificationNotFound" => "분류가 삭제됨",
        "invalidAlbumMembership" => "앨범에 넣을 파일이 서버에 없음",
        "invalidClassificationAssignment" => "분류할 파일이 서버에 없음",
        "lifecycleTransitionRefused" => "서버에서 허용하지 않는 변경",
        "operationConflict" => "서버에서 처리하지 못함",
        "revisionConflict" => "다른 기기에서 먼저 바뀜",
        "dependencyDropped" => "앞선 변경이 취소됨",
        "workTrashed" => "작품이 휴지통에 있음",
        "similarityKeptByTabletDecision" => "태블릿 유사 이미지 검토에서 남기기로 함",
        "epochChanged" => "서버 라이브러리가 새로 설정됨",
        "targetMissing" => "캐릭터가 삭제됨",
        "assetMissing" => "이미지가 휴지통에 있거나 삭제됨",
        "assetChanged" => "이미지 내용이 바뀜",
        "protectedReference" => "캐릭터의 레퍼런스 이미지",

        _ => "서버와 이 PC의 변경 상태 확인 필요",
    }
}
fn count(v: &Value) -> u64 {
    v.as_u64().unwrap_or_default()
}
fn display(app: &Trial, health: &Value, acknowledged: bool) {
    let mut rows = Vec::new();
    let mut issues = 0;
    let mut dropped = 0;
    let mut add = |title: String, info: &str, warning: bool| {
        rows.push(ToolRow {
            warning,
            ..row(title, info, "", "")
        });
    };
    for (domain, name) in [
        ("albums", "앨범"),
        ("classifications", "분류"),
        ("collections", "컬렉션"),
    ] {
        let d = &health[domain];
        let blocked = count(&d["blockedCount"]);
        let waiting = count(&d["waitingCount"]);
        let stopped = count(&d["droppedCount"]);
        if blocked > 0 {
            issues += blocked;
            add(
                format!("{name} · 서버가 거절한 변경 {blocked}개"),
                "전송 중단 · 서버 상태 확인 필요",
                true,
            );
        }
        if waiting > 0 {
            add(
                format!("{name} · 전송 대기 {waiting}개"),
                "관련 파일 업로드 후 전송",
                false,
            );
        }
        if stopped > 0 {
            dropped += stopped;
            add(
                format!("{name} · 취소된 변경 {stopped}개"),
                reason(&d["lastDropReason"]),
                false,
            );
        }
    }
    let assets = &health["assets"];
    if assets["stopped"] == true {
        issues += 1;
        add("휴지통·복원 전송 중단".into(), "자동 재시도", true);
    }
    let files = count(&assets["materializationFailures"]);
    if files > 0 {
        issues += files;
        add(
            format!("서버에서 받지 못한 파일 {files}개"),
            "원본 파일과 서버 연결 확인 필요",
            true,
        );
    }
    for (k, label) in [
        ("authorityPassFailure", "라이브러리 동기화"),
        ("assetLaneFailure", "에셋 전송"),
    ] {
        let lane = &health[k];
        if !lane["code"].is_null() {
            issues += 1;
            add(
                format!("{label} · {}", reason(&lane["code"])),
                lane["at"].as_str().unwrap_or_default(),
                true,
            );
        }
    }
    if health["authorityHeld"] == true
        || assets["held"] == true
        || health["syncHold"]["held"] == true
    {
        add(
            "보내기 보류 중".into(),
            "보류 해제 후 PC의 변경 전송",
            false,
        );
    }
    let tablet = count(&health["syncHold"]["tabletWait"]["count"]);
    if tablet > 0 {
        add(
            format!("태블릿 동기화 대기 {tablet}개"),
            "태블릿 연결 상태 확인 필요",
            false,
        );
    }
    let rejected = count(&assets["rejectedCount"]);
    if rejected > 0 {
        dropped += rejected;
        add(
            format!("휴지통·복원 취소 {rejected}개"),
            reason(&assets["rejectedReason"]),
            false,
        );
        for item in assets["rejectedAssets"].as_array().into_iter().flatten() {
            let title = if app.get_safe_only() {
                "에셋 변경 취소"
            } else {
                item["name"].as_str().unwrap_or("에셋 변경 취소")
            };
            add(title.into(), reason(&item["reason"]), false);
        }
    }
    let excluded = &health["characterExclusions"];
    let skipped = count(&excluded["skippedCount"]);
    if skipped > 0 {
        add(
            format!("태블릿 캐릭터 제외 미적용 {skipped}개"),
            reason(&excluded["lastSkipReason"]),
            false,
        );
    }
    if dropped > 0 {
        rows.push(row(
            format!("취소된 변경 알림 {dropped}개"),
            "서버 상태 유지 · 확인한 알림만 목록에서 숨김",
            "ack",
            "알림 확인",
        ));
    }
    let sync = app.get_server_ready();
    rows.insert(
        0,
        ToolRow {
            alternate: if sync {
                "sync".into()
            } else {
                Default::default()
            },
            secondary: "지금 동기화".into(),
            ..row(
                "이 PC의 동기화 기록",
                "현재 라이브러리의 마지막 처리 결과",
                "load",
                "새로고침",
            )
        },
    );
    let text = if acknowledged {
        "알림 확인 완료 · "
    } else {
        ""
    };
    present(
        app,
        "동기화 문제",
        &format!("{text}문제 {issues}개 · 취소된 변경 {dropped}개"),
        rows,
    );
}
pub(super) fn handle(app: &Trial, state: &Rc<Session>, action: &str) {
    match action {
        "sync" if app.get_server_ready() => {
            app.invoke_sync_now();
            app.global::<PcTools>()
                .set_status("동기화 요청됨 · 처리 후 새로고침으로 결과 확인".into());
            return;
        }
        "load" | "ack" => {}
        _ => return,
    }
    let ack = action == "ack";
    let root = state.root.clone();
    let active = (state.writer)();
    present(app, "동기화 문제", "기록 확인 중", Vec::new());
    run(
        app,
        "동기화 기록 확인 중",
        move |_| {
            let owner = editor(Some(root), active)?;
            Ok(owner.inner.pc_sync_health(ack)?)
        },
        move |app, data| display(app, &data, ack),
    );
}
