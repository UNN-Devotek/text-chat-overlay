FROM rust:1.100.1-slim-bookworm AS build
WORKDIR /relay
COPY Cargo.toml Cargo.lock ./
COPY src src
RUN cargo build --locked --release --bin mock-relay -j 6

FROM gcr.io/distroless/cc-debian12:nonroot
COPY --from=build /relay/target/release/mock-relay /mock-relay
USER 65532:65532
ENV TCO_MOCK_BIND=0.0.0.0:8080
EXPOSE 8080
HEALTHCHECK --interval=30s --timeout=5s CMD ["/mock-relay","healthcheck"]
ENTRYPOINT ["/mock-relay"]
