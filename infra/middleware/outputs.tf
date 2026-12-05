output "wake_url" {
  description = "IAM-authenticated function URL for POST /v1/wake/join and GET /v1/wake/status."
  value       = aws_lambda_function_url.wake.function_url
}

output "registry_table" {
  value = aws_dynamodb_table.server_registry.name
}
