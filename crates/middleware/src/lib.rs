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

const RETRY_AFTER_SECONDS: u32 = 5;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Warmth {
    Stopped,
    Waking,
    Ready,
    Draining,
    Failed,
}

impl Warmth {
    pub fn from_instance_state(state: &str) -> Self {
        match state {
            "stopped" => Self::Stopped,
            "pending" => Self::Waking,
            "running" => Self::Ready,
            "stopping" | "shutting-down" => Self::Draining,
            _ => Self::Failed,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Stopped => "stopped",
            Self::Waking => "waking",
            Self::Ready => "ready",
            Self::Draining => "draining",
            Self::Failed => "failed",
        }
    }
}

async fn lookup(cloud: &impl Cloud, region: &str) -> Result<(RegistryRow, Warmth), CloudError> {
    let row = cloud
        .registry_row(region)
        .await?
        .ok_or_else(|| CloudError("no registry row for region".into()))?;
    let state = cloud.instance_state(&row.instance_id).await?;
    Ok((row, Warmth::from_instance_state(&state)))
}

pub async fn join(cloud: &impl Cloud, region: &str, _body: &str) -> Response {
    let (row, warmth) = match lookup(cloud, region).await {
        Ok(found) => found,
        Err(_) => return boot_failed(region),
    };
    match warmth {
        Warmth::Ready => ready(region, &row),
        Warmth::Waking | Warmth::Draining => waking(region),
        Warmth::Failed => boot_failed(region),
        Warmth::Stopped => match cloud.start_instance(&row.instance_id).await {
            Ok(()) => waking(region),
            Err(_) => boot_failed(region),
        },
    }
}

pub async fn status(cloud: &impl Cloud, region: &str, _world: &str) -> Response {
    let (max_players, warmth) = match lookup(cloud, region).await {
        Ok((row, warmth)) => (row.max_players, warmth),
        Err(_) => (0, Warmth::Failed),
    };
    let retry_after_seconds = if warmth == Warmth::Waking {
        json!(RETRY_AFTER_SECONDS)
    } else {
        Value::Null
    };
    Response {
        status: 200,
        body: json!({
            "region": region,
            "state": warmth.as_str(),
            "players_online": 0,
            "max_players": max_players,
            "lease_holder": Value::Null,
            "retry_after_seconds": retry_after_seconds,
        }),
    }
}

fn ready(region: &str, row: &RegistryRow) -> Response {
    Response {
        status: 200,
        body: json!({
            "region": region,
            "state": "ready",
            "upstream": format!("{}:{}", row.upstream_host, row.upstream_port),
            "lease_holder": Value::Null,
            "players_online": 0,
            "max_players": row.max_players,
        }),
    }
}

fn waking(region: &str) -> Response {
    failure(region, 503, "WAKING", "Server is waking up; retry shortly.", true)
}

fn boot_failed(region: &str) -> Response {
    failure(region, 502, "BOOT_FAILED", "Server could not be started.", false)
}

pub fn not_found() -> Response {
    failure("", 404, "DENIED", "Request denied.", false)
}

fn failure(region: &str, status: u16, code: &str, message: &str, retryable: bool) -> Response {
    let retry_after_seconds = if retryable {
        json!(RETRY_AFTER_SECONDS)
    } else {
        Value::Null
    };
    Response {
        status,
        body: json!({
            "region": region,
            "error": {
                "code": code,
                "message": message,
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

    #[test]
    fn instance_states_map_to_contract_warmth() {
        assert_eq!(Warmth::from_instance_state("stopped"), Warmth::Stopped);
        assert_eq!(Warmth::from_instance_state("pending"), Warmth::Waking);
        assert_eq!(Warmth::from_instance_state("running"), Warmth::Ready);
        assert_eq!(Warmth::from_instance_state("stopping"), Warmth::Draining);
        assert_eq!(Warmth::from_instance_state("terminated"), Warmth::Failed);
    }

    #[tokio::test]
    async fn join_on_running_instance_returns_ready_with_upstream() {
        let cloud = FakeCloud::with_state("running");

        let response = join(&cloud, "us-east-1", VALID_JOIN).await;

        assert_eq!(response.status, 200);
        assert_eq!(response.body["state"], "ready");
        assert_eq!(response.body["region"], "us-east-1");
        assert_eq!(response.body["upstream"], "10.0.0.5:25565");
        assert_eq!(response.body["max_players"], 15);
        assert!(cloud.starts.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn status_reports_warmth_without_starting() {
        let cloud = FakeCloud::with_state("stopped");

        let response = status(&cloud, "us-east-1", "default").await;

        assert_eq!(response.status, 200);
        assert_eq!(response.body["state"], "stopped");
        assert_eq!(response.body["retry_after_seconds"], Value::Null);
        assert!(cloud.starts.lock().unwrap().is_empty());
    }

    #[tokio::test]
    async fn status_while_waking_asks_to_retry() {
        let cloud = FakeCloud::with_state("pending");

        let response = status(&cloud, "us-east-1", "default").await;

        assert_eq!(response.body["state"], "waking");
        assert_eq!(response.body["retry_after_seconds"], 5);
    }
}
