variable "region" {
  description = "AWS region of the game server; the one row of ops.server_registry."
  type        = string
  default     = "us-east-1"
}

variable "instance_id" {
  description = "EC2 instance id of the game server."
  type        = string

  validation {
    condition     = can(regex("^i-[0-9a-f]{8,17}$", var.instance_id))
    error_message = "instance_id must look like i-0123456789abcdef0."
  }
}

variable "upstream_host" {
  description = "Private host the front door proxies to."
  type        = string
}

variable "upstream_port" {
  description = "Game port on the upstream host."
  type        = number
  default     = 25565
}

variable "max_players" {
  description = "Player cap (ADR-001)."
  type        = number
  default     = 15
}

variable "lambda_zip" {
  description = "Path to the built Lambda zip (bootstrap binary for arm64)."
  type        = string
}
