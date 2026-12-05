use aws_sdk_dynamodb::types::AttributeValue;
use lambda_http::{Body, Error, Request, RequestExt, Response, run, service_fn};
use std::collections::HashMap;
use std::sync::Arc;
use talus_middleware::{Cloud, CloudError, RegistryRow, join, status};

struct AwsCloud {
    dynamodb: aws_sdk_dynamodb::Client,
    ec2: aws_sdk_ec2::Client,
    table: String,
}

fn text(item: &HashMap<String, AttributeValue>, key: &str) -> Result<String, CloudError> {
    item.get(key)
        .and_then(|value| value.as_s().ok())
        .cloned()
        .ok_or_else(|| CloudError(format!("registry field {key} missing")))
}

fn number<T: std::str::FromStr>(
    item: &HashMap<String, AttributeValue>,
    key: &str,
) -> Result<T, CloudError> {
    item.get(key)
        .and_then(|value| value.as_n().ok())
        .and_then(|value| value.parse().ok())
        .ok_or_else(|| CloudError(format!("registry field {key} invalid")))
}

impl Cloud for AwsCloud {
    async fn registry_row(&self, region: &str) -> Result<Option<RegistryRow>, CloudError> {
        let output = self
            .dynamodb
            .get_item()
            .table_name(&self.table)
            .key("region", AttributeValue::S(region.to_string()))
            .send()
            .await
            .map_err(|error| CloudError(error.to_string()))?;
        let Some(item) = output.item() else {
            return Ok(None);
        };
        Ok(Some(RegistryRow {
            instance_id: text(item, "instance_id")?,
            upstream_host: text(item, "upstream_host")?,
            upstream_port: number(item, "upstream_port")?,
            max_players: number(item, "max_players")?,
        }))
    }

    async fn instance_state(&self, instance_id: &str) -> Result<String, CloudError> {
        let output = self
            .ec2
            .describe_instances()
            .instance_ids(instance_id)
            .send()
            .await
            .map_err(|error| CloudError(error.to_string()))?;
        output
            .reservations()
            .first()
            .and_then(|reservation| reservation.instances().first())
            .and_then(|instance| instance.state())
            .and_then(|state| state.name())
            .map(|name| name.as_str().to_string())
            .ok_or_else(|| CloudError("instance not found".into()))
    }

    async fn start_instance(&self, instance_id: &str) -> Result<(), CloudError> {
        self.ec2
            .start_instances()
            .instance_ids(instance_id)
            .send()
            .await
            .map(|_| ())
            .map_err(|error| CloudError(error.to_string()))
    }
}

async fn handle(cloud: &AwsCloud, region: &str, request: Request) -> Result<Response<Body>, Error> {
    let body = std::str::from_utf8(request.body().as_ref()).unwrap_or("");
    let world = request
        .query_string_parameters()
        .first("world")
        .unwrap_or("default")
        .to_string();
    let result = match (request.method().as_str(), request.uri().path()) {
        ("POST", "/v1/wake/join") => join(cloud, region, body).await,
        ("GET", "/v1/wake/status") => status(cloud, region, &world).await,
        _ => talus_middleware::not_found(),
    };
    Ok(Response::builder()
        .status(result.status)
        .header("content-type", "application/json")
        .body(Body::from(result.body.to_string()))?)
}

#[tokio::main]
async fn main() -> Result<(), Error> {
    let region = std::env::var("AWS_REGION")?;
    let table = std::env::var("WAKE_REGISTRY_TABLE")?;
    let config = aws_config::load_defaults(aws_config::BehaviorVersion::latest()).await;
    let cloud = Arc::new(AwsCloud {
        dynamodb: aws_sdk_dynamodb::Client::new(&config),
        ec2: aws_sdk_ec2::Client::new(&config),
        table,
    });
    let region = Arc::new(region);
    run(service_fn(move |request: Request| {
        let cloud = Arc::clone(&cloud);
        let region = Arc::clone(&region);
        async move { handle(&cloud, &region, request).await }
    }))
    .await
}
