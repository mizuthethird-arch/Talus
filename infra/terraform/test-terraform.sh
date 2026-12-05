#!/usr/bin/env bash
# Checks the bootstrap Terraform (fmt + validate) in Docker. Run from the Talus folder: bash infra/terraform/test-terraform.sh
set -euo pipefail
export MSYS_NO_PATHCONV=1

IMAGE="hashicorp/terraform:1.9"
SOURCE="$(pwd -W 2>/dev/null || pwd)"

test -f infra/terraform/main.tf || { echo "FAIL: infra/terraform/main.tf missing"; exit 1; }

docker run --rm -v "$SOURCE/infra/terraform:/work:ro" -w /work "$IMAGE" fmt -check -diff -recursive
docker run --rm --entrypoint sh -v "$SOURCE/infra/terraform:/work:ro" -w /tmp "$IMAGE" -c \
  'cp /work/*.tf /tmp/ && terraform init -backend=false -input=false && terraform validate'
echo "PASS terraform fmt and validate"
