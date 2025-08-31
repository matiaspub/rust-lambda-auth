# ===== Build stage =====
FROM rust:1.85-bullseye AS builder
WORKDIR /app

# Cache deps
COPY Cargo.toml Cargo.lock ./
RUN mkdir -p src && echo "fn main() {}" > src/main.rs
RUN cargo build --release

# Project build
COPY src ./src
COPY migrations ./migrations
COPY seeds ./seeds
RUN cargo build --release

# ===== Runtime (AWS Lambda provided:al2023) =====
FROM public.ecr.aws/lambda/provided:al2023
# binary should be placed in bootstrap
COPY --from=builder /app/target/release/lambda-auth /var/runtime/bootstrap
COPY --from=builder /app/target/release/lambda-auth /var/task/bootstrap

RUN chmod +x /var/runtime/bootstrap /var/task/bootstrap
# Port 8080 internal, gonna map to 9000
CMD [ "bootstrap" ]
