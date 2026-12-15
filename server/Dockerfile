# Base images pinned by digest; Dependabot proposes updates (.github/dependabot.yml).
FROM rust:1-bookworm@sha256:e8e9a26557403bec5a37ba8b0c3f57ec0992f984ade7dee820071ab418a86b85 AS build
WORKDIR /src
COPY Cargo.* ./
COPY src src
COPY static static
COPY locales locales
# The version the server shows and reports (0.11.0-rc.1); without it: the crate version plus -dev.
ARG VERSION=""
RUN if [ -n "$VERSION" ]; then export NOTIFLAG_VERSION="$VERSION"; fi; cargo build --release --locked

FROM debian:bookworm-slim@sha256:e67eeead736ff7bbe258ef088bff683635c561b1fcfefad0806c1df4ab49ce0e
# Links the published package to its repository so the workflow token may push it.
ARG SOURCE_URL=""
ARG VERSION=""
LABEL org.opencontainers.image.source="${SOURCE_URL}" \
      org.opencontainers.image.url="https://notiflag.de" \
      org.opencontainers.image.documentation="https://notiflag.de/en/docs/" \
      org.opencontainers.image.title="Notiflag server" \
      org.opencontainers.image.description="Outages and maintenance as a bar on every Windows PC, from your monitoring" \
      org.opencontainers.image.licenses="AGPL-3.0-or-later" \
      org.opencontainers.image.version="${VERSION}"
# Optional: drop PEM CA certificates (*.crt) into server/ca/ to trust an internal LDAP CA.
COPY ca/ /usr/local/share/ca-certificates/
RUN apt-get update \
 && apt-get install -y --no-install-recommends ca-certificates libssl3 \
 && update-ca-certificates \
 && rm -rf /var/lib/apt/lists/* \
 && useradd -r -u 10001 app && mkdir /data && chown app:app /data
USER app
COPY --from=build /src/target/release/notiflag-server /usr/local/bin/notiflag-server
# Release images carry the client installer (placed in server/dist/ by the pipeline); local builds may leave it empty.
COPY dist/ /opt/notiflag/
EXPOSE 8080
ENTRYPOINT ["/usr/local/bin/notiflag-server"]
