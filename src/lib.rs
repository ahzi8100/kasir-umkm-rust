//! Kasir UMKM: aplikasi web kasir dan stok untuk toko kecil.
//!
//! Alur setiap request: middleware → `routes` → `services` → database.
//! Hanya `services` yang menjalankan SQL. Lihat `docs/PERANCANGAN.md`.

use axum::Router;

pub mod auth;
pub mod config;
pub mod error;
pub mod models;
pub mod routes;
pub mod services;
pub mod state;
pub mod util;
pub mod views;

pub use state::AppState;

/// Membuat aplikasi axum lengkap dari state yang sudah siap.
///
/// Fungsi ini dipakai `main.rs` saat server berjalan dan juga oleh tes HTTP,
/// sehingga tes menguji router yang sama persis dengan aplikasi sungguhan.
pub fn buat_app(state: AppState) -> Router {
    routes::router(state)
}
