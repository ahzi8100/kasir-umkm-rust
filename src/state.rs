//! State bersama yang bisa dipakai setiap handler.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::Config;

/// Data yang dibagikan ke semua request.
///
/// axum meng-clone state ini untuk setiap request, jadi isinya harus murah
/// di-clone. `PgPool` sudah berisi `Arc` di dalamnya, sedangkan `Config`
/// kita bungkus dengan `Arc` agar clone hanya menambah penghitung referensi,
/// bukan menyalin seluruh isi konfigurasi.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
}

impl AppState {
    pub fn baru(db: PgPool, config: Config) -> AppState {
        AppState {
            db,
            config: Arc::new(config),
        }
    }
}
