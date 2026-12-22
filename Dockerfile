ARG DATA=imported
FROM python:3.13-slim-trixie AS imported
COPY tools/import_resources.py /import_resources.py
RUN python /import_resources.py /data
COPY tools/check_resources.py /check_resources.py
RUN --network=none python -B /check_resources.py /data
COPY languages /data/languages

FROM scratch AS independent
COPY tests/packs /data/languages

FROM ${DATA} AS data
FROM rust:1.90-slim-bookworm AS deps
WORKDIR /build
ENV CARGO_BUILD_JOBS=2
COPY Cargo.toml Cargo.lock ./
RUN cargo fetch --locked

FROM deps AS build
COPY src src
RUN --network=none --mount=type=cache,id=proof-build,sharing=locked,target=/build/target \
    cargo build --release --frozen && install -m755 target/release/languagerule /usr/local/bin/

# Fast contributor checks. No dependency on the imported data stage.
FROM build AS core-test
RUN --network=none --mount=type=cache,id=proof-build,sharing=locked,target=/build/target \
    cargo test --release --frozen --lib --bins -- --test-threads=1 && \
    cargo test --release --frozen --doc && \
    RUSTDOCFLAGS="-D warnings" cargo doc --release --frozen --no-deps --lib

FROM build AS test
COPY --from=data /data /data
COPY examples examples
COPY tests tests
RUN --network=none --mount=type=cache,id=proof-build,sharing=locked,target=/build/target \
    cargo test --release --frozen -- --test-threads=1

FROM build AS replay
COPY --from=data /data /data
COPY examples examples
RUN --network=none --mount=type=cache,id=proof-build,sharing=locked,target=/build/target \
    cargo build --release --frozen --example replay && install -m755 target/release/examples/replay /usr/local/bin/
ENTRYPOINT ["replay"]

FROM build AS context-audit
COPY --from=data /data /data
COPY examples examples
RUN --network=none --mount=type=cache,id=proof-build,sharing=locked,target=/build/target \
    cargo build --release --frozen --example context_audit && install -m755 target/release/examples/context_audit /usr/local/bin/
USER 65534:65534
ENTRYPOINT ["context_audit"]

FROM debian:bookworm-slim AS runtime
COPY --from=build /usr/local/bin/languagerule /usr/local/bin/
COPY --from=data /data /data
USER 65534:65534
ENTRYPOINT ["languagerule"]
