use super::*;

pub(super) fn size(n: u64) -> String {
    match n {
        0..1024 => format!("{n} B"),
        1024..1048576 => format!("{:.1} KiB", n as f64 / 1024.),
        _ => format!("{:.1} MiB", n as f64 / 1048576.),
    }
}
fn progress(n: u64, total: u64) -> String {
    if total == 0 {
        size(n)
    } else {
        format!(
            "{} / {} · {:.0}%",
            size(n),
            size(total),
            n.min(total) as f64 * 100. / total as f64
        )
    }
}
fn route(s: Option<&str>) -> &'static str {
    match s {
        Some("lan") => "직접 연결",
        Some("tailscale") => "Tailscale",
        _ => "서버 경유",
    }
}
fn button(row: &mut ToolRow, id: &str, verb: &str, label: &str) {
    let key = format!("{verb}:{id}").into();
    if row.action.is_empty() {
        row.action = key;
        row.verb = label.into();
    } else {
        row.alternate = key;
        row.secondary = label.into();
    }
}

pub(super) fn rows(
    data: &api::Snapshot,
    target: Option<&api::DeviceView>,
    inbox: bool,
) -> Vec<ToolRow> {
    let visible = |id: Option<&str>, name: Option<&str>| {
        let matches = |d: &api::DeviceView| match id {
            Some(key) => d.device_id == key,
            None => name == Some(d.name.as_str()),
        };
        target.is_some_and(matches) || !data.devices.iter().any(matches)
    };
    let mut result = vec![];
    let mut add = |at: Option<&str>, peer: Option<&str>, mut item: ToolRow| {
        let dt = at.and_then(|s| chrono::DateTime::parse_from_rfc3339(s).ok());
        let date = dt
            .map(|t| {
                t.with_timezone(&chrono::Local)
                    .format("%m-%d %H:%M")
                    .to_string()
            })
            .unwrap_or_default();
        item.detail = format!("{} · {} · {date}", item.detail, peer.unwrap_or("이전 기기")).into();
        result.push((dt, item));
    };
    for r in &data.incoming {
        if !visible(r.from_device.as_deref(), r.from_name.as_deref()) {
            continue;
        }
        let failed = r.state == "failed";
        let state = if failed {
            "받기 실패"
        } else {
            "받는 중"
        };
        let mut item = row(
            format!("{state} · {}", r.file_name),
            r.message
                .clone()
                .unwrap_or_else(|| progress(r.done, r.size_bytes)),
            "",
            "",
        );
        if failed {
            item.warning = true;
            button(&mut item, &r.transfer_id, "retry", "다시 받기");
        }
        button(&mut item, &r.transfer_id, "decline", "받지 않기");
        add(r.created_at.as_deref(), r.from_name.as_deref(), item);
    }
    for r in data.outgoing.iter().filter(|_| !inbox) {
        if !visible(r.to_device.as_deref(), r.to_name.as_deref()) {
            continue;
        }
        let phase = match r.state {
            "delivered" => "전송 완료",
            "cancelled" if r.message.as_deref().is_some_and(|s| s.contains("거절")) => {
                "수신 거절"
            }
            "cancelled" => "전송 취소",
            "failed" => "전송 실패",
            "interrupted" => "전송 중단",
            "expired" => "기간 만료",
            "uploading" => "보내는 중",
            "hashing" => "파일 확인 중",
            "zipping" => "폴더 압축 중",
            "waiting" => "상대 기기 수신 대기",
            _ => "전송 대기",
        };
        let mut text = r.message.clone().unwrap_or_else(|| match r.state {
            "uploading" | "hashing" | "zipping" => progress(r.done, r.size_bytes),
            "delivered" => format!("{} · {}", size(r.size_bytes), route(r.route)),
            _ => size(r.size_bytes),
        });
        if let Some(note) = r.note.as_ref() {
            text.push_str(" · ");
            text.push_str(note);
        }
        let mut item = row(format!("{phase} · {}", r.file_name), text, "", "");
        item.warning = matches!(r.state, "failed" | "interrupted" | "expired");
        if r.retryable {
            button(&mut item, &r.transfer_id, "retry", "다시 보내기");
        }
        if r.cancellable {
            if r.state == "failed" {
                button(&mut item, &r.transfer_id, "clear", "기록 지우기");
            } else {
                button(&mut item, &r.transfer_id, "cancel", "전송 취소");
            }
        }
        add(r.created_at.as_deref(), r.to_name.as_deref(), item);
    }
    for r in &data.received {
        if !visible(r.from_device.as_deref(), r.from_name.as_deref()) {
            continue;
        }
        let mut item = row(
            format!("받음 · {}", r.file_name),
            if r.exists {
                format!("{} · {}", size(r.size_bytes), route(r.route))
            } else {
                "파일 이동 또는 삭제됨".into()
            },
            "",
            "",
        );
        if r.exists {
            button(&mut item, &r.transfer_id, "open", "열기");
            button(&mut item, &r.transfer_id, "reveal", "위치 보기");
        }
        add(Some(&r.received_at), r.from_name.as_deref(), item);
    }
    result.sort_by_key(|r| std::cmp::Reverse(r.0));
    if result.is_empty() {
        return vec![row(
            "전송 기록 없음",
            "기기별로 최근 전송 내역 표시",
            "",
            "",
        )];
    }
    result.into_iter().map(|(_, row)| row).collect()
}
