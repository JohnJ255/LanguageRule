ARG DATA=imported
# Optional offline Parquet reader for tests/natural.py only. Not an
# ancestor of the application, build, test or data stages (linux/amd64).
FROM python:3.13-slim-trixie AS evaluation-reader
RUN python -m pip install --no-cache-dir --disable-pip-version-check --no-deps --only-binary=:all: \
    "duckdb @ https://files.pythonhosted.org/packages/53/32/256df3dbaa198c58539ad94f9a41e98c2c8ff23f126b8f5f52c7dcd0a738/duckdb-1.4.4-cp313-cp313-manylinux_2_26_x86_64.manylinux_2_28_x86_64.whl#sha256=7df7351328ffb812a4a289732f500d621e7de9942a3a2c9b6d4afcf4c0e72526"
USER 65534:65534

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

# Independent statistics experiment; not a runtime dependency or a language pack.
FROM build AS word-pairs
COPY examples/word_pairs.rs examples/word_pairs.rs
RUN --network=none --mount=type=cache,id=proof-build,sharing=locked,target=/build/target \
    cargo test --release --frozen --example word_pairs -- --test-threads=1 && \
    cargo build --release --frozen --example word_pairs && install -m755 target/release/examples/word_pairs /usr/local/bin/
USER 65534:65534
ENTRYPOINT ["word_pairs"]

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
