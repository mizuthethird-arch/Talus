FROM rust:1.97-bookworm@sha256:0e2bcaef56d041a486784e54104a81aebe0da44bd03019bd70bc0401e42e4a97

RUN useradd --create-home --uid 10001 ci

WORKDIR /work
COPY scripts/ scripts/
COPY docs/ docs/

USER ci
ENTRYPOINT ["bash", "scripts/ci.sh"]
