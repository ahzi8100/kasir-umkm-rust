# syntax=docker/dockerfile:1
#
# Image produksi Kasir UMKM, dibangun dalam dua tahap (multi-stage):
#
# 1. "pembangun": image Rust resmi yang lengkap (compiler, linker, header C)
#    untuk mengompilasi binary release. Image ini besar, sekitar 1,5 GB.
# 2. "runtime": Debian slim yang hanya berisi binary dan folder static/.
#    Template Askama dan file migrasi sudah tertanam di dalam binary.
#
# Kedua tahap memakai Debian versi yang sama (bookworm), sehingga binary yang
# dikompilasi di tahap 1 cocok dengan pustaka C (glibc) di tahap 2.

# Versi Rust dikunci agar build ulang berbulan-bulan kemudian memakai compiler
# yang sama dengan yang sudah dites. Naikkan dengan sengaja, lalu tes ulang.
ARG RUST_VERSION=1.100

FROM rust:${RUST_VERSION}-bookworm AS pembangun
WORKDIR /app

# Hanya file yang dibutuhkan untuk kompilasi; lihat juga .dockerignore.
COPY Cargo.toml Cargo.lock build.rs ./
COPY src src
COPY migrations migrations
COPY templates templates

# Cache mount BuildKit menyimpan crate yang sudah diunduh dan hasil kompilasi
# di antara build, sehingga build berikutnya hanya mengompilasi yang berubah.
# Folder target/ berada di cache, jadi binary disalin keluar sebelum RUN selesai.
RUN --mount=type=cache,target=/usr/local/cargo/registry \
    --mount=type=cache,target=/app/target \
    cargo build --release --locked \
    && cp target/release/kasir-umkm /usr/local/bin/kasir-umkm

FROM debian:bookworm-slim AS runtime

# ca-certificates untuk koneksi TLS keluar, seandainya database dipindah ke
# layanan terkelola yang mewajibkan TLS. Zona waktu sudah tertanam (chrono-tz).
RUN apt-get update \
    && apt-get install -y --no-install-recommends ca-certificates \
    && rm -rf /var/lib/apt/lists/*

# Pengguna biasa tanpa hak root dan tanpa shell login. Jika ada celah di
# aplikasi, penyerang hanya mendapat hak pengguna ini di dalam container.
RUN useradd --system --uid 10001 --no-create-home --shell /usr/sbin/nologin kasir

WORKDIR /app
COPY --from=pembangun /usr/local/bin/kasir-umkm /usr/local/bin/kasir-umkm
COPY static static

USER kasir
ENV ALAMAT_SERVER=0.0.0.0:3000 \
    STATIC_DIR=/app/static \
    RUST_LOG=kasir_umkm=info,tower_http=info
EXPOSE 3000
CMD ["kasir-umkm"]
