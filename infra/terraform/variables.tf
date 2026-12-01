variable "region" {
  description = "AWS region."
  type        = string
  default     = "us-east-1"
}

variable "state_bucket_name" {
  description = "Globally unique name for the Terraform state bucket."
  type        = string
}

variable "lock_table_name" {
  description = "DynamoDB table used for state locking."
  type        = string
  default     = "talus-terraform-lock"
}

variable "budget_limit_usd" {
  description = "Monthly budget limit in USD."
  type        = string
  default     = "20"
}

variable "budget_alert_email" {
  description = "Email that receives budget alarms."
  type        = string
}
