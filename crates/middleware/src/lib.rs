use serde_json::{Value, json};
use std::future::Future;

pub const MAX_BODY_BYTES: usize = 4096;

#[derive(Debug, Clone, PartialEq)]
pub struct RegistryRow {
    pub instance_id: String,
    pub upstream_host: String,
    pub upstream_port: u16,
    pub max_players: u32,
}

#[derive(Debug)]
pub struct CloudError(pub String);

/** Reads `ops.server_registry` and controls the game-server instance: AWS in production, a fake in tests. */
pub trait Cloud {
    fn registry_row(
        &self,
        region: &str,
    ) -> impl Future<Output = Result<Option<RegistryRow>, CloudError>> + Send;
    fn instance_state(
        &self,
        instance_id: &str,
    ) -> impl Future<Output = Result<String, CloudError>> + Send;
    fn start_instance(&self, instance_id: &str)
    -> impl Future<Output = Result<(), CloudError>> + Send;
}

pub struct Response {
    pub status: u16,
    pub body: Value,
}

pub async fn join(cloud: &impl Cloud, region: &str, _body: &str) -> Response {
    let row = match cloud.registry_row(region).await {
        Ok(Some(row)) => row,
        _ => return failure(region, 502, "BOOT_FAILED", false),
    };
    if cloud.start_instance(&row.instance_id).await.is_err() {
        return failure(region, 502, "BOOT_FAILED", false);
    }
    failure(region, 503, "WAKING", true)
}

pub fn not_found() -> Response {
    failure("", 404, "DENIED", false)
}

fn failure(region: &str, status: u16, code: &str, retryable: bool) -> Response {
    let retry_after_seconds = if retryable { json!(5) } else { Value::Null };
    Response {
        status,
        body: json!({
            "region": region,
            "error": {
                "code": code,
                "message": "Server is waking up; retry shortly.",
                "retryable": retryable,
                "retry_after_seconds": retry_after_seconds,
            }
        }),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    const VALID_JOIN: &str = r#"{"player_uuid":"550e8400-e29b-41d4-a716-446655440000","player_name":"TalusPlayer","world":"default"}"#;

    struct FakeCloud {
        row: Option<RegistryRow>,
        state: Mutex<String>,
        start_fails: bool,
        starts: Mutex<Vec<String>>,
    }

    impl FakeCloud {
        fn with_state(state: &str) -> Self {
            Self {
                row: Some(RegistryRow {
                    instance_id: "i-0123456789abcdef0".into(),
                    upstream_host: "10.0.0.5".into(),
                    upstream_port: 25565,
                    max_players: 15,
                }),
                state: Mutex::new(state.into()),
                start_fails: false,
                starts: Mutex::new(Vec::new()),
            }
        }
    }

    impl Cloud for FakeCloud {
        async fn registry_row(&self, region: &str) -> Result<Option<RegistryRow>, CloudError> {
            Ok(self.row.clone().filter(|_| region == "us-east-1"))
        }

        async fn instance_state(&self, _instance_id: &str) -> Result<String, CloudError> {
            Ok(self.state.lock().unwrap().clone())
        }

        async fn start_instance(&self, instance_id: &str) -> Result<(), CloudError> {
            if self.start_fails {
                return Err(CloudError("InsufficientInstanceCapacity".into()));
            }
            self.starts.lock().unwrap().push(instance_id.into());
            *self.state.lock().unwrap() = "pending".into();
            Ok(())
        }
    }

    #[tokio::test]
    async fn join_on_stopped_instance_boots_it_and_returns_the_region() {
        let cloud = FakeCloud::with_state("stopped");

        let response = join(&cloud, "us-east-1", VALID_JOIN).await;

        assert_eq!(response.status, 503);
        assert_eq!(response.body["region"], "us-east-1");
        assert_eq!(response.body["error"]["code"], "WAKING");
        assert_eq!(
            *cloud.starts.lock().unwrap(),
            vec!["i-0123456789abcdef0".to_string()]
        );
    }
}
