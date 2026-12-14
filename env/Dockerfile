FROM docker.1panel.live/curlimages/curl:latest AS curl-runtime

FROM docker.1panel.live/oven/bun:1

# 从 curl 运行镜像复制 arm64 curl 和它所需的 musl 运行库。
COPY --from=curl-runtime /usr/bin/curl /usr/local/libexec/curl
COPY --from=curl-runtime /usr/lib/ /opt/curl/lib/
COPY --from=curl-runtime /lib/ld-musl-aarch64.so.1 /lib/ld-musl-aarch64.so.1
COPY --from=curl-runtime /cacert.pem /etc/ssl/cert.pem

RUN for link in /opt/curl/lib/*.so*; do \
        target="$(readlink "$link" || true)"; \
        case "$target" in /*) ln -sf "$(basename "$target")" "$link" ;; esac; \
    done \
    && printf '%s\n' \
        '#!/bin/sh' \
        'export LD_LIBRARY_PATH=/opt/curl/lib' \
        'export CURL_CA_BUNDLE=/etc/ssl/cert.pem' \
        'exec /usr/local/libexec/curl "$@"' \
        > /usr/local/bin/curl \
    && chmod 755 /usr/local/bin/curl
