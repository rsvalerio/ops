# syntax=docker/dockerfile:1
#
# Written by `ops init --rust --service`: the release binary on Debian slim,
# run as a non-root user, with its state in the /data volume.
#
# Base images are pinned by digest; bump the tag and digest together.
# `ops init --rust --service --check` holds the Rust tag to mise.toml's rust
# pin, every FROM to a digest and the BINARY switch below. The rest of this
# file is yours.

# Where the binary comes from: `source` compiles it in the builder stage;
# `dist` copies a prebuilt one from dist-bin/ in the build context, which the
# release (forge's publish-ghcr, `binary: dist`) and docker.yml fill. BuildKit
# skips the stage not selected, so `dist` compiles nothing.
ARG BINARY=source

FROM rust:1.100.0-slim-trixie@sha256:24516ae4487ab804e3db145c93f7240e58e225587ab9b7c62ea31a218727bf67 AS builder
WORKDIR /src
COPY . .
# The registry and target/ are BuildKit cache mounts, so a rebuild after a
# source change reuses the compiled dependencies. target/ is not in the image,
# so the binary is copied out in the same step.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/src/target \
    cargo build --profile dist --locked --bin __APP__ \
    && cp target/dist/__APP__ /usr/local/bin/__APP__

FROM builder AS binary-source

FROM scratch AS binary-dist
COPY dist-bin/__APP__ /usr/local/bin/__APP__

FROM binary-${BINARY} AS binary

# Debian slim rather than distroless: the HEALTHCHECK needs a shell (bash's
# /dev/tcp stands in for curl), and outbound TLS verifies against the system
# roots, which ca-certificates provides.
FROM debian:trixie-slim@sha256:8aa5a7bf5a1955bddbe7d74fcdd0b91ab30e74362a8b73af672b0481b35b44a0
# The upgrade picks up Debian security fixes published after the pinned digest.
RUN apt-get update \
    && apt-get upgrade -y --no-install-recommends \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/* \
    && useradd --system --uid 10001 --user-group --home-dir /data --no-create-home __APP__ \
    && mkdir /data \
    && chown __APP__:__APP__ /data
COPY --from=binary /usr/local/bin/__APP__ /usr/local/bin/__APP__
ENV __ENV___DATA_DIR=/data \
    __ENV___LISTEN=0.0.0.0:__PORT__
VOLUME ["/data"]
EXPOSE __PORT__
USER 10001:10001
# Up when /healthz answers 200. __ENV___LISTEN is fixed to port __PORT__ here;
# a container that changes the port overrides the healthcheck too.
HEALTHCHECK --interval=30s --timeout=5s --start-period=10s --retries=3 \
    CMD ["bash", "-c", "exec 3<>/dev/tcp/127.0.0.1/__PORT__ && printf 'GET /healthz HTTP/1.0\\r\\nHost: localhost\\r\\n\\r\\n' >&3 && read -r _ status _ <&3 && [ \"$status\" = 200 ]"]
ENTRYPOINT ["/usr/local/bin/__APP__"]
