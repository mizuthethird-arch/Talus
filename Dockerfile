FROM rust:1.85.1-bookworm@sha256:e51d0265072d2d9d5d320f6a44dde6b9ef13653b035098febd68cce8fa7c0bc4

RUN useradd --create-home --uid 10001 ci

WORKDIR /work
COPY scripts/ scripts/
COPY docs/ docs/

USER ci
ENTRYPOINT ["bash", "scripts/ci.sh"]
