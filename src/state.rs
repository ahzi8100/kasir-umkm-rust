//! State bersama yang bisa dipakai setiap handler.

use std::sync::Arc;

use sqlx::PgPool;

use crate::config::Config;
use crate::services::batas_login::BatasLogin;

/// Data yang dibagikan ke semua request.
///
/// axum meng-clone state ini untuk setiap request, jadi isinya harus murah
/// di-clone. `PgPool` sudah berisi `Arc` di dalamnya, sedangkan `Config` dan
/// `BatasLogin` kita bungkus dengan `Arc` agar clone hanya menambah penghitung
/// referensi. Untuk `BatasLogin` ini juga berarti semua request melihat dan
/// mengubah catatan yang sama, bukan salinannya masing-masing.
#[derive(Clone)]
pub struct AppState {
    pub db: PgPool,
    pub config: Arc<Config>,
    pub batas_login: Arc<BatasLogin>,
}

impl AppState {
    pub fn baru(db: PgPool, config: Config) -> AppState {
        AppState {
            db,
            config: Arc::new(config),
            batas_login: Arc::new(BatasLogin::baru()),
        }
    }
}
