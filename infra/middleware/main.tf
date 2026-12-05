terraform {
  required_version = ">= 1.5"

  required_providers {
    aws = {
      source  = "hashicorp/aws"
      version = "~> 5.0"
    }
  }
}

provider "aws" {
  region = var.region
}

data "aws_caller_identity" "current" {}

resource "aws_dynamodb_table" "server_registry" {
  name         = "ops.server_registry"
  billing_mode = "PAY_PER_REQUEST"
  hash_key     = "region"

  attribute {
    name = "region"
    type = "S"
  }

  server_side_encryption {
    enabled = true
  }
}

resource "aws_dynamodb_table_item" "us_east" {
  table_name = aws_dynamodb_table.server_registry.name
  hash_key   = aws_dynamodb_table.server_registry.hash_key

  item = jsonencode({
    region        = { S = var.region }
    instance_id   = { S = var.instance_id }
    upstream_host = { S = var.upstream_host }
    upstream_port = { N = tostring(var.upstream_port) }
    max_players   = { N = tostring(var.max_players) }
  })
}

data "aws_iam_policy_document" "assume_lambda" {
  statement {
    actions = ["sts:AssumeRole"]

    principals {
      type        = "Service"
      identifiers = ["lambda.amazonaws.com"]
    }
  }
}

resource "aws_iam_role" "wake" {
  name               = "talus-wake-lambda"
  assume_role_policy = data.aws_iam_policy_document.assume_lambda.json
}

data "aws_iam_policy_document" "wake" {
  statement {
    actions   = ["dynamodb:GetItem"]
    resources = [aws_dynamodb_table.server_registry.arn]
  }

  statement {
    actions   = ["ec2:StartInstances"]
    resources = ["arn:aws:ec2:${var.region}:${data.aws_caller_identity.current.account_id}:instance/${var.instance_id}"]
  }

  statement {
    actions   = ["ec2:DescribeInstances"]
    resources = ["*"]
  }

  statement {
    actions   = ["logs:CreateLogStream", "logs:PutLogEvents"]
    resources = ["${aws_cloudwatch_log_group.wake.arn}:*"]
  }
}

resource "aws_iam_role_policy" "wake" {
  name   = "talus-wake-lambda"
  role   = aws_iam_role.wake.id
  policy = data.aws_iam_policy_document.wake.json
}

resource "aws_cloudwatch_log_group" "wake" {
  name              = "/aws/lambda/talus-wake"
  retention_in_days = 14
}

resource "aws_lambda_function" "wake" {
  function_name    = "talus-wake"
  role             = aws_iam_role.wake.arn
  runtime          = "provided.al2023"
  architectures    = ["arm64"]
  handler          = "bootstrap"
  filename         = var.lambda_zip
  source_code_hash = filebase64sha256(var.lambda_zip)
  memory_size      = 128
  timeout          = 10

  environment {
    variables = {
      WAKE_REGISTRY_TABLE = aws_dynamodb_table.server_registry.name
    }
  }

  depends_on = [aws_cloudwatch_log_group.wake]
}

resource "aws_lambda_function_url" "wake" {
  function_name      = aws_lambda_function.wake.function_name
  authorization_type = "AWS_IAM"
}
