# ==============================================================================
# Stage 1 — Toolchain (Arch Linux with pinned digest)
# ==============================================================================
FROM archlinux/archlinux@sha256:615b4f548dbad63d0352a63cec797b8b6a4b8638eb1af58bf346a7d386c7f06f AS toolchain

RUN pacman -Syu --noconfirm \
        base-devel \
        rustup \
        cmake \
        curl \
        git \
    && pacman -Scc --noconfirm

ENV PATH="/root/.cargo/bin:${PATH}"

# Rust stable + WASM target
RUN rustup default stable \
    && rustup target add wasm32-unknown-unknown

# Dioxus CLI (pinned to match dioxus = 0.7.9 in Cargo.toml)
RUN cargo install dioxus-cli --version "=0.7.9" --locked

# Lightweight HTTP static server binary
RUN cargo install simple-http-server --root /srv-out \
    && strip /srv-out/bin/simple-http-server

# dumb-init (PID 1 signal handler)
RUN curl -fsSL -o /usr/local/bin/dumb-init \
        https://github.com/Yelp/dumb-init/releases/download/v1.2.5/dumb-init_1.2.5_x86_64 \
    && chmod +x /usr/local/bin/dumb-init

# ==============================================================================
# Stage 2 — Dependency cache (Accelerates rebuilds)
# ==============================================================================
FROM toolchain AS deps

WORKDIR /build

COPY Cargo.toml Cargo.lock Dioxus.toml ./

# Compile dependencies in release mode using stub main
RUN mkdir -p src \
    && printf 'fn main() {}\n' > src/main.rs \
    && cargo build --release --target wasm32-unknown-unknown 2>/dev/null || true \
    && rm -rf src \
          target/wasm32-unknown-unknown/release/.fingerprint/json-query-creator-* \
          target/release/.fingerprint/json-query-creator-*

# ==============================================================================
# Stage 3 — Test + Release Build
# ==============================================================================
FROM deps AS builder

COPY src    ./src
COPY assets ./assets

# 1. Native unit tests
RUN cargo test --release

# 2. WASM static analysis
RUN cargo check --target wasm32-unknown-unknown

# 3. Production WASM build
RUN dx build --release

# ==============================================================================
# Stage 4 — Hardened Arch Linux Runtime (Exact pinned digest)
# ==============================================================================
FROM archlinux/archlinux@sha256:615b4f548dbad63d0352a63cec797b8b6a4b8638eb1af58bf346a7d386c7f06f AS runner

# PID-1 signal handler
COPY --from=toolchain /usr/local/bin/dumb-init /usr/local/bin/dumb-init

# HTTP server binary
COPY --from=toolchain /srv-out/bin/simple-http-server /usr/local/bin/server

# Compiled WASM + HTML assets
COPY --from=builder --chown=10001:10001 /build/target/dx/json-query-creator/release/web/public /app/dist

# Security Hardening: Remove SUID/SGID bits
RUN find / -xdev \( -perm -4000 -o -perm -2000 \) -type f -exec chmod a-s {} + 2>/dev/null || true

# Security Hardening: Create unprivileged user & group
RUN groupadd -g 10001 appgroup && \
    useradd -u 10001 -g appgroup -s /sbin/nologin -M appuser

# Security Hardening: Purge package manager, caches, and download utilities
RUN rm -rf /var/cache/pacman/pkg/* /var/lib/pacman/sync/* \
    && rm -f /usr/bin/pacman /usr/bin/pacman-key /usr/bin/curl /usr/bin/wget /usr/bin/fetch /usr/bin/git /usr/bin/bsdtar

# Lock down file permissions
RUN chmod -R 555 /app \
    && chown -R 10001:10001 /app

WORKDIR /app/dist

USER 10001:10001

EXPOSE 8080

ENTRYPOINT ["/usr/local/bin/dumb-init", "--"]
CMD ["/usr/local/bin/server", "--ip", "0.0.0.0", "--port", "8080", "--index", "."]
