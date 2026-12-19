FROM ghcr.io/cirruslabs/android-sdk:36

# Inlined from https://github.com/cirruslabs/docker-images-flutter/blob/master/sdk/Dockerfile
ARG FLUTTER_VERSION=3.50.0
ENV FLUTTER_HOME=/sdks/flutter \
    FLUTTER_VERSION=${FLUTTER_VERSION}
ENV FLUTTER_ROOT=${FLUTTER_HOME}
ENV PATH=${PATH}:${FLUTTER_HOME}/bin:${FLUTTER_HOME}/bin/cache/dart-sdk/bin
RUN git clone --depth 1 --branch ${FLUTTER_VERSION} https://github.com/flutter/flutter.git ${FLUTTER_HOME}
RUN yes | flutter doctor --android-licenses \
    && flutter doctor \
    && chown -R root:root ${FLUTTER_HOME}
RUN flutter precache --android

# Configurable version parameters
ARG RUST_VERSION=1.93.1
ARG RUST_NIGHTLY_VERSION=2025-02-01
ARG NODE_VERSION=22.11.0
ARG YARN_VERSION=1.22.22

# Environment variables
ENV DEBIAN_FRONTEND=noninteractive
ENV CARGO_TERM_COLOR=always
ENV PIP_BREAK_SYSTEM_PACKAGES=1

# Install system dependencies
RUN apt-get update && apt-get install -y \
    build-essential \
    clang \
    cmake \
    gh \
    ninja-build \
    pkg-config \
    libclang-dev \
    libgtk-3-dev \
    liblzma-dev \
    libstdc++-12-dev \
    mesa-utils \
    python3-pip \
    unzip \
    xz-utils \
    && rm -rf /var/lib/apt/lists/*

# Android SDK platform-tools, CMake, NDK packages, and Chrome for Testing
# Chrome for Testing only provides linux-x86_64 chromedriver binaries on arm64.
# Docker Desktop can emulate them, but the image still needs the
# matching x86_64 runtime libraries.
# References:
# - Debian multiarch: https://wiki.debian.org/Multiarch/HOWTO
# - Docker Desktop emulation: https://docs.docker.com/build/guide/multi-platform/#qemu
RUN if [ "$(dpkg --print-architecture)" = "arm64" ]; then \
        sed -i '/^Signed-By:/a Architectures: arm64' /etc/apt/sources.list.d/ubuntu.sources \
        && dpkg --add-architecture amd64 \
        && printf '%s\n' \
            'Types: deb' \
            'URIs: http://archive.ubuntu.com/ubuntu/' \
            'Suites: noble noble-updates noble-backports' \
            'Components: main universe restricted multiverse' \
            'Architectures: amd64' \
            'Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg' \
            '' \
            'Types: deb' \
            'URIs: http://security.ubuntu.com/ubuntu/' \
            'Suites: noble-security' \
            'Components: main universe restricted multiverse' \
            'Architectures: amd64' \
            'Signed-By: /usr/share/keyrings/ubuntu-archive-keyring.gpg' \
            > /etc/apt/sources.list.d/ubuntu-amd64.sources \
        && apt-get update && apt-get install -y \
            libc6:amd64 \
            libdbus-1-3:amd64 \
            libgcc-s1:amd64 \
            libglib2.0-0:amd64 \
            libnspr4:amd64 \
            libnss3:amd64 \
            libstdc++6:amd64 \
            libxcb1:amd64 \
            zlib1g:amd64 \
        && rm -rf /var/lib/apt/lists/*; \
    fi
ENV LD_LIBRARY_PATH="/lib/x86_64-linux-gnu:/usr/lib/x86_64-linux-gnu"

# Configure pip to allow system package installation (PEP 668)
RUN mkdir -p /etc/pip && \
    echo "[global]\nbreak-system-packages = true" > /etc/pip/pip.conf

# Install Rust
SHELL ["/bin/bash", "-c"]
RUN curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh -s -- -y --default-toolchain ${RUST_VERSION} && \
    export PATH="$HOME/.cargo/bin:$PATH" && \
    rustup component add rustfmt clippy llvm-tools-preview && \
    rustup target add wasm32-unknown-unknown && \
    rustup toolchain install "nightly-${RUST_NIGHTLY_VERSION}" && \
    rustup component add rust-src llvm-tools-preview --toolchain "nightly-${RUST_NIGHTLY_VERSION}" && \
    rustup target add wasm32-unknown-unknown --toolchain "nightly-${RUST_NIGHTLY_VERSION}"
ENV PATH="/root/.cargo/bin:${PATH}"

# Install Node.js and npm from official multi-arch binaries.
RUN ARCH="$(dpkg --print-architecture)" && \
    case "$ARCH" in \
        amd64) NODE_ARCH="x64" ;; \
        arm64) NODE_ARCH="arm64" ;; \
        *) echo "Unsupported architecture: $ARCH" >&2; exit 1 ;; \
    esac && \
    curl -fsSL "https://nodejs.org/dist/v${NODE_VERSION}/node-v${NODE_VERSION}-linux-${NODE_ARCH}.tar.xz" \
        | tar -xJ -C /usr/local --strip-components=1

# Install wasm-pack for web tests (using cargo for better reliability)
RUN cargo install wasm-pack --version 0.15.1 --locked

# Install extra CLI tools used by internal generation and coverage workflows
# Pin cargo-expand to keep its Rust requirement compatible with this image.
RUN cargo install cargo-expand --version 1.0.127 --locked && \
    cargo install cargo-llvm-cov --version 0.6.24 --locked && \
    npm install -g all-contributors-cli "yarn@${YARN_VERSION}"

# Install Chromium for web tests (headless testing). Google Chrome does not
# provide Linux arm64 builds yet, and Ubuntu's chromium-browser package is snap.
ARG PLAYWRIGHT_VERSION=1.59.1
ENV PLAYWRIGHT_BROWSERS_PATH=/opt/ms-playwright
RUN npm install -g "playwright@${PLAYWRIGHT_VERSION}" && \
    playwright install --with-deps chromium && \
    ln -s "$(find "${PLAYWRIGHT_BROWSERS_PATH}" -path "*/chrome-linux*/chrome" -type f | head -n 1)" /usr/bin/google-chrome && \
    CHROMIUM_VERSION="$(node -e "const b=require('/usr/local/lib/node_modules/playwright/node_modules/playwright-core/browsers.json'); console.log(b.browsers.find(x=>x.name==='chromium').browserVersion)")" && \
    ARCH="$(dpkg --print-architecture)" && \
    case "$ARCH" in \
        amd64|arm64) \
            CHROMEDRIVER_PLATFORM="linux64" && \
            curl -fsSL \
                "https://storage.googleapis.com/chrome-for-testing-public/${CHROMIUM_VERSION}/${CHROMEDRIVER_PLATFORM}/chromedriver-${CHROMEDRIVER_PLATFORM}.zip" \
                -o /tmp/chromedriver.zip && \
            unzip -q /tmp/chromedriver.zip -d /tmp && \
            install -m 0755 "/tmp/chromedriver-${CHROMEDRIVER_PLATFORM}/chromedriver" /usr/local/bin/chromedriver && \
            rm -rf /tmp/chromedriver.zip "/tmp/chromedriver-${CHROMEDRIVER_PLATFORM}" ;; \
        *) echo "Unsupported architecture: $ARCH" >&2; exit 1 ;; \
    esac
ENV CHROME_BIN=/usr/bin/google-chrome

# Working directory
WORKDIR /workspace

RUN flutter --version && \
    dart --version && \
    node --version && \
    npm --version && \
    yarn --version && \
    cargo --version && \
    rustup toolchain list | grep "nightly-${RUST_NIGHTLY_VERSION}" && \
    rustup target list --installed | grep wasm32-unknown-unknown && \
    rustup target list --toolchain "nightly-${RUST_NIGHTLY_VERSION}" --installed | grep wasm32-unknown-unknown && \
    rustup component list --installed | grep llvm-tools && \
    rustup component list --toolchain "nightly-${RUST_NIGHTLY_VERSION}" --installed | grep rust-src && \
    cargo expand --version && \
    cargo llvm-cov --version && \
    gh --version && \
    wasm-pack --version && \
    all-contributors --version && \
    "${CHROME_BIN}" --version && \
    (chromedriver --version || { \
        [ "$(dpkg --print-architecture)" = "arm64" ] \
            && echo "chromedriver installed but cannot run; amd64 emulation is unavailable"; \
    })

# Default command
CMD ["bash"]
