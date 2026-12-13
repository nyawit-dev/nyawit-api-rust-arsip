# Image CLI Nyawit API (batch 6): build release cli saja,
# jalankan mock/run/import/docs di container.
#   docker build -t nyawit-api-cli .
#   docker run --rm -p 4010:4010 -v "$PWD:/work" nyawit-api-cli mock serve /work/collection.nyawit.yaml --port 4010 --host 0.0.0.0
#   docker run --rm -v "$PWD:/work" nyawit-api-cli run /work/collection.nyawit.yaml
FROM rust:1-bookworm AS build
WORKDIR /src
COPY . .
RUN cargo build --release -p cli && cp target/release/nyawit-api-cli /nyawit-api-cli

FROM debian:bookworm-slim
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*
COPY --from=build /nyawit-api-cli /usr/local/bin/nyawit-api-cli
ENV NYAWIT_API_HOME=/data
VOLUME ["/data"]
EXPOSE 4010
ENTRYPOINT ["nyawit-api-cli"]
CMD ["--help"]
