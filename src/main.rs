//! Titik masuk aplikasi: membaca konfigurasi, menyiapkan log dan database,
//! menjalankan migrasi, lalu menjalankan server sampai dihentikan.

use std::time::Duration;

use anyhow::Context;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use kasir_umkm::config::Config;
use kasir_umkm::{AppState, buat_app};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    // File .env bersifat opsional: di produksi variabel bisa diisi langsung.
    dotenvy::dotenv().ok();

    tracing_subscriber::fmt()
        .with_env_filter(
            EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| EnvFilter::new("kasir_umkm=info,tower_http=info")),
        )
        .init();

    let config = Config::dari_env().context("konfigurasi tidak valid, periksa file .env")?;

    let db = PgPoolOptions::new()
        .max_connections(10)
        // Jangan menunggu terlalu lama saat database mati, supaya /health
        // cepat membalas 503.
        .acquire_timeout(Duration::from_secs(3))
        .connect(&config.database_url)
        .await
        .context(
            "gagal terhubung ke database, apakah `docker compose up -d db` sudah dijalankan?",
        )?;

    // Migrasi ditanam ke binary saat kompilasi dan dijalankan setiap startup.
    // Migrasi yang sudah pernah dijalankan dilewati.
    sqlx::migrate!()
        .run(&db)
        .await
        .context("gagal menjalankan migrasi database")?;

    let alamat = config.alamat_server;
    let state = AppState::baru(db, config);
    let app = buat_app(state);

    let listener = TcpListener::bind(alamat)
        .await
        .with_context(|| format!("gagal membuka alamat {alamat}"))?;
    tracing::info!("server berjalan di http://{alamat}");

    axum::serve(listener, app)
        .with_graceful_shutdown(sinyal_berhenti())
        .await
        .context("server berhenti karena error")?;

    tracing::info!("server berhenti dengan rapi");
    Ok(())
}

/// Selesai saat pengguna menekan Ctrl+C atau saat Docker mengirim SIGTERM.
///
/// Dengan graceful shutdown, request yang sedang berjalan diselesaikan dulu
/// sebelum server benar-benar berhenti.
async fn sinyal_berhenti() {
    let ctrl_c = async {
        if let Err(error) = tokio::signal::ctrl_c().await {
            tracing::error!(%error, "gagal mendengarkan Ctrl+C");
        }
    };

    #[cfg(unix)]
    let terminate = async {
        match tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()) {
            Ok(mut sinyal) => {
                sinyal.recv().await;
            }
            Err(error) => {
                tracing::error!(%error, "gagal mendengarkan SIGTERM");
                std::future::pending::<()>().await;
            }
        }
    };

    // Di Windows tidak ada SIGTERM; tunggu selamanya agar hanya Ctrl+C yang berlaku.
    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }
    tracing::info!("sinyal berhenti diterima, menutup server...");
}
