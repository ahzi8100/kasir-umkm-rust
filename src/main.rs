//! Titik masuk aplikasi: membaca konfigurasi, menyiapkan log dan database,
//! menjalankan migrasi, lalu menjalankan server sampai dihentikan.

use std::io::IsTerminal;
use std::time::Duration;

use anyhow::Context;
use chrono::Utc;
use sqlx::postgres::PgPoolOptions;
use tokio::net::TcpListener;
use tracing_subscriber::EnvFilter;

use kasir_umkm::config::Config;
use kasir_umkm::services;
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
        // Warna hanya untuk terminal. Di Docker, output masuk ke file log, dan
        // kode warna ANSI hanya membuatnya sulit dibaca.
        .with_ansi(std::io::stdout().is_terminal())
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

    // Akun pemilik pertama dibuat dari .env jika tabel pengguna masih kosong.
    let dibuat = services::auth::bootstrap_pemilik(
        &db,
        config.pemilik_username.as_deref(),
        config.pemilik_password.as_deref(),
    )
    .await
    .context("gagal menyiapkan akun pemilik pertama")?;
    if dibuat {
        tracing::warn!(
            username = config.pemilik_username.as_deref().unwrap_or_default(),
            "akun pemilik pertama dibuat dari .env; segera login dan ganti password-nya"
        );
    }

    let alamat = config.alamat_server;
    let state = AppState::baru(db, config);

    // Tugas latar: bersihkan sesi kedaluwarsa dan catatan login gagal setiap jam.
    tokio::spawn(bersihkan_berkala(state.clone()));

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

/// Setiap jam, selama server berjalan: menghapus sesi kedaluwarsa dan
/// catatan login gagal yang sudah lewat 15 menit.
///
/// `tokio::spawn` menjalankan fungsi ini sebagai tugas terpisah. Karena tugas
/// itu bisa hidup lebih lama dari `main`, ia harus memiliki datanya sendiri:
/// itulah sebabnya state di-clone lalu dipindahkan (`move`) ke sini. Clone
/// `AppState` murah, dan `batas_login` di dalamnya menunjuk ke objek yang sama
/// dengan yang dipakai handler login, karena dibungkus `Arc`.
async fn bersihkan_berkala(state: AppState) {
    let mut jeda = tokio::time::interval(Duration::from_secs(60 * 60));
    loop {
        jeda.tick().await;
        let sekarang = Utc::now();
        match services::auth::bersihkan_sesi_kedaluwarsa(&state.db, sekarang).await {
            Ok(0) => {}
            Ok(jumlah) => tracing::info!(jumlah, "sesi kedaluwarsa dibersihkan"),
            Err(error) => tracing::warn!(%error, "gagal membersihkan sesi kedaluwarsa"),
        }
        state.batas_login.bersihkan(sekarang);
    }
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
