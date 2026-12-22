# Builds the secret store server. Build from the repository root:
#   docker build -f tools/secret_store/Dockerfile -t secret-store .
#
# TLS is terminated by the deployment (proxy/ingress), the server speaks HTTP.
# Match the distroless cc-debian12 runtime's glibc.
FROM debian:bookworm-slim AS build

RUN apt-get update \
    && apt-get install -y --no-install-recommends \
        build-essential \
        ca-certificates \
        cmake \
        curl \
        git \
        perl \
        pkg-config \
    && rm -rf /var/lib/apt/lists/*

ARG BAZELISK_VERSION=1.27.0
ARG TARGETARCH
RUN case "${TARGETARCH}" in \
        amd64) bazelisk_arch=amd64 ;; \
        arm64) bazelisk_arch=arm64 ;; \
        *) echo "unsupported architecture: ${TARGETARCH}" >&2; exit 1 ;; \
    esac \
    && curl -fsSL \
        "https://github.com/bazelbuild/bazelisk/releases/download/v${BAZELISK_VERSION}/bazelisk-linux-${bazelisk_arch}" \
        -o /usr/local/bin/bazel \
    && chmod +x /usr/local/bin/bazel

WORKDIR /src
COPY . .
RUN bazel build -c opt //tools/secret_store:secret_store

FROM gcr.io/distroless/cc-debian12:nonroot

COPY --from=build /src/bazel-bin/tools/secret_store/secret_store /usr/local/bin/secret_store
COPY --from=build /src/tools/secret_store/container-config.json /etc/secret-store/config.json

VOLUME /var/lib/secret-store
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/secret_store", "serve", "--config", "/etc/secret-store/config.json"]
