# Copyright 2026 The Ratelix Authors
# SPDX-License-Identifier: Apache-2.0

FROM --platform=linux/amd64 debian:trixie-slim@sha256:110eb7328fd5fe79e6ffe98b9049db1d444f645f6978f5b3575aefdf998d4dea

ARG DEBIAN_SNAPSHOT=20261218T000000Z
ARG BAZEL_VERSION=9.3.1
ARG BAZEL_SHA256=7f775b54bbec487efaf0f49ccda1d2ed02cd34f582edfdd6aeeec76e39ef585c
ARG RUSTUP_VERSION=1.29.4
ARG RUSTUP_SHA256=dd881cd289f588cae10e098b675fe77e2dc66cba7246a2ef2381f33a0f363c13
ARG RUST_TOOLCHAIN=nightly-2026-08-15

ENV DEBIAN_FRONTEND=noninteractive \
    LC_ALL=C.UTF-8 \
    RUSTUP_HOME=/opt/rustup \
    CARGO_HOME=/opt/cargo \
    PATH=/opt/cargo/bin:/usr/local/sbin:/usr/local/bin:/usr/sbin:/usr/bin:/sbin:/bin

# One day's snapshot of the archive, so that two builds of this file install the same package versions.
RUN printf 'Types: deb\nURIs: http://snapshot.debian.org/archive/debian/%s\nSuites: trixie\nComponents: main\nCheck-Valid-Until: no\nSigned-By: /usr/share/keyrings/debian-archive-keyring.gpg\n' \
        "$DEBIAN_SNAPSHOT" > /etc/apt/sources.list.d/debian.sources \
 && apt-get update \
 && apt-get install --yes --no-install-recommends \
        bash ca-certificates coreutils curl diffutils file findutils g++ gawk gcc git libc6-dev make patch \
        python3 sed tar unzip xz-utils zip \
 && rm -rf /var/lib/apt/lists/*

RUN curl --proto '=https' --tlsv1.2 -fsSL -o /tmp/rustup-init \
        "https://static.rust-lang.org/rustup/archive/${RUSTUP_VERSION}/x86_64-unknown-linux-gnu/rustup-init" \
 && echo "${RUSTUP_SHA256}  /tmp/rustup-init" | sha256sum --check --strict \
 && chmod +x /tmp/rustup-init \
 && /tmp/rustup-init -y --no-modify-path --profile minimal --default-toolchain none \
 && rm /tmp/rustup-init \
 && rustup toolchain install "$RUST_TOOLCHAIN" --profile minimal --component clippy,rustfmt \
        --target x86_64-unknown-linux-musl \
 && chmod -R a+rX /opt/rustup /opt/cargo

RUN curl --proto '=https' --tlsv1.2 -fsSL -o /usr/local/bin/bazel \
        "https://github.com/bazelbuild/bazel/releases/download/${BAZEL_VERSION}/bazel-${BAZEL_VERSION}-linux-x86_64" \
 && echo "${BAZEL_SHA256}  /usr/local/bin/bazel" | sha256sum --check --strict \
 && chmod a+rx /usr/local/bin/bazel

# The scripts run as the caller's user, who copies the repository here.
RUN mkdir -p /work && chmod 1777 /work
WORKDIR /work
