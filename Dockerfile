# ========================
# Build Stage
# ========================
FROM rust:alpine3.24 AS builder

# Install build dependencies
RUN apk add --no-cache \
    musl-dev \
    pkgconfig \
    build-base \
    curl

# Set the working directory
WORKDIR /usr/src/app

# Copy over Cargo.toml and Cargo.lock for dependency caching
COPY Cargo.toml Cargo.lock ./

# Copy over all the source code
COPY . .

# Build the gateway in release mode
RUN cargo build -p pakrr-gateway --release

# Strip the binary to reduce size
RUN strip target/release/pakrr-gateway

# ========================
# Runtime Stage
# ========================
FROM alpine:3.24

# Install runtime dependencies (only ca-certificates)
RUN apk add --no-cache ca-certificates

# Copy the compiled binary from the builder stage
COPY --from=builder /usr/src/app/target/release/pakrr-gateway /usr/local/bin/pakrr-gateway

# Set the working directory
WORKDIR /usr/local/bin

# Expose the port the pakrr gateway listens on (should match that of config.toml)
EXPOSE 8080/tcp 6881/udp

# Set the default command to run the gateway binary
CMD ["pakrr-gateway", "--config=/config.toml"]
