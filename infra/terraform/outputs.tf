output "state_bucket" {
  value = aws_s3_bucket.state.id
}

output "lock_table" {
  value = aws_dynamodb_table.lock.name
}

output "state_access_policy_arn" {
  value = aws_iam_policy.state_access.arn
}
