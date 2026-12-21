//! Native settings use the same library configuration, session gates and
//! Windows credential targets as the original desktop client.
use super::{MemoEditor, super::credential};
use crate::cloud::models::CloudSyncConfig;
mod publish;
use serde_json::{json, Value};

impl MemoEditor {
    pub fn pc_cloud_settings(
        &self,
        op: &str,
        expected: &str,
        input: &str,
    ) -> Result<Value, String> {
        let library = &self.0;
        let mut config = library
            .cloud_sync_config()
            .map_err(|_| "서버 설정 읽기 실패")?;
        let mut receive = library
            .cloud_capture_enabled()
            .map_err(|_| "수신 설정 읽기 실패")?;
        if op != "load" && config.api_base_url.as_deref().unwrap_or_default() != expected {
            return Err("서버 주소 변경됨 · 설정 다시 열기 필요".into());
        }
        let mut message = String::new();
        match op {
            "load" => {}
            "address" | "receive" | "replicate" => {
                let mut endpoint = config.api_base_url;
                let mut enabled = config.enabled;
                if op == "address" {
                    let input = input.trim();
                    if input.is_empty() {
                        endpoint = None;
                    } else {
                        let parsed =
                            url::Url::parse(input).map_err(|_| "서버 주소 형식 확인 필요")?;
                        if parsed.query().is_some() || parsed.host_str().is_none() {
                            return Err("서버 주소만 입력 가능".into());
                        }
                        endpoint = Some(input.into());
                    }
                } else if op == "receive" {
                    receive = input == "on";
                } else {
                    enabled = input == "on";
                }
                if (enabled || receive) && endpoint.is_none() {
                    return Err(
                        "서버 주소 필요 · 주소를 지우려면 받기와 복제를 먼저 끄십시오.".into(),
                    );
                }
                config = library
                    .set_cloud_settings(
                        CloudSyncConfig {
                            enabled,
                            api_base_url: endpoint,
                        },
                        receive,
                    )
                    .map_err(|_| "서버 주소 또는 설정 저장 실패")?;
                message = if op == "address" {
                    "주소 저장 완료 · 연결 확인 권장"
                } else {
                    "저장 완료 · 다음 동기화부터 적용"
                }
                .into();
            }
            "api" | "publisher" | "delete-api" | "delete-publisher" => {
                match op {
                    "api" => credential::set_cloud_api_token_os(input),
                    "publisher" => credential::set_cloud_publisher_token_os(input),
                    "delete-api" => credential::delete_cloud_api_token_os(),
                    _ => credential::delete_cloud_publisher_token_os(),
                }
                .map_err(|_| "키 변경 실패 · 입력 및 Windows 자격 증명 확인 필요")?;
                message = if op.starts_with("delete-") {
                    "키 삭제 완료"
                } else {
                    "키 저장 완료"
                }
                .into();
            }
            "test" => {
                let pending = library
                    .test_cloud_capture_connection()
                    .map_err(|_| "연결 실패 · 주소와 연결 키 확인 필요")?;
                message = format!("연결됨 · 서버 수집 대기 {pending}건");
            }
            "hold" | "release" => {
                let gate = library
                    .set_cloud_sync_hold(expected, op == "hold")
                    .map_err(|_| "송신 상태 변경 실패 · 설정 다시 확인 필요")?;
                message = if gate.release_after_restart {
                    "다음 실행부터 송신 재개"
                } else if gate.held {
                    "이 PC의 송신 보류 중"
                } else {
                    "송신 가능"
                }
                .into();
            }
            _ => return Err("지원하지 않는 서버 설정".into()),
        }
        let status = config
            .api_base_url
            .as_deref()
            .map(|endpoint| library.cloud_sync_hold(endpoint))
            .transpose()
            .map_err(|_| "송신 보류 상태 확인 실패")?;
        let api =
            credential::cloud_api_token_status().map_err(|_| "Windows 연결 키 상태 확인 실패")?;
        let publisher = credential::cloud_publisher_token_status()
            .map_err(|_| "Windows 송신 키 상태 확인 실패")?;
        Ok(
            json!({"address":config.api_base_url.unwrap_or_default(),"receive":receive,"replicate":config.enabled,
            "api":api,"publisher":publisher,"held":status.as_ref().is_some_and(|s|s.held),
            "restart":status.as_ref().is_some_and(|s|s.release_after_restart),
            "waiting":status.map_or(0,|s|s.tablet_wait.count),"message":message}),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::library::Library;
    #[test]
    fn pc_cloud_controls_keep_keys_separate_and_release_after_restart() {
        let dir = tempfile::tempdir().unwrap();
        let library = Library::open(dir.path()).unwrap();
        library.use_machine_settings(dir.path().join("machine.json"));
        let editor = MemoEditor(library);
        let address = "https://fixture.invalid";
        editor.pc_cloud_settings("address", "", address).unwrap();
        let run = |op, input| editor.pc_cloud_settings(op, address, input).unwrap();
        run("api", "test-client-value");
        let both = run("publisher", "test-publisher-value");
        assert_eq!(both["api"], true);
        assert_eq!(both["publisher"], true);
        assert!(!both.to_string().contains("test-"));
        run("receive", "on");
        run("replicate", "on");
        let held = run("hold", "");
        assert_eq!(held["held"], true);
        assert_eq!(held["receive"], true);
        assert_eq!(held["replicate"], true);
        assert_eq!(run("release", "")["restart"], true);
        let one = run("delete-api", "");
        assert_eq!(one["api"], false);
        assert_eq!(one["publisher"], true);
        run("delete-publisher", "");
    }
}
