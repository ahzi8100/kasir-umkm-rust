//! Daftar rute aplikasi dan middleware yang membungkusnya.
//!
//! Lapisan `routes` membaca input, memeriksa hak akses, memanggil service, lalu
//! merender template. Lapisan ini tidak menulis SQL.

use std::time::Duration;

use axum::Router;
use axum::http::{HeaderValue, header};
use axum::middleware;
use axum::routing::{get, post};
use tower_http::limit::RequestBodyLimitLayer;
use tower_http::services::ServeDir;
use tower_http::set_header::SetResponseHeaderLayer;
use tower_http::timeout::TimeoutLayer;
use tower_http::trace::{DefaultMakeSpan, DefaultOnResponse, TraceLayer};
use tracing::Level;

use crate::state::AppState;
use crate::{auth as autentikasi, error};

pub mod akun;
pub mod auth;
pub mod beranda;
pub mod dasbor;
pub mod kasir;
pub mod kategori;
pub mod laporan;
pub mod pengaturan;
pub mod pengguna;
pub mod produk;
pub mod stok;
pub mod transaksi;

/// Isian form tombol aktif/nonaktif yang dipakai beberapa halaman.
#[derive(serde::Deserialize)]
pub struct AktifForm {
    /// Status tujuan: `true` untuk mengaktifkan, `false` untuk menonaktifkan.
    /// Mengirim status tujuan (bukan "balikkan status") membuat klik ganda aman.
    pub aktif: String,
}

impl AktifForm {
    pub fn nilai(&self) -> bool {
        self.aktif == "true"
    }
}

/// Ukuran body request paling besar. Form terbesar di aplikasi ini jauh di bawahnya.
pub const MAKS_BODY: usize = 64 * 1024;

/// Lama maksimal satu request diproses sebelum dihentikan.
pub const BATAS_WAKTU: Duration = Duration::from_secs(30);

/// Content-Security-Policy: browser hanya memuat skrip, gaya, dan gambar dari
/// server ini sendiri. Skrip inline ditolak, jadi XSS yang lolos pun tidak bisa
/// menjalankan JavaScript. `'unsafe-inline'` hanya untuk gaya (atribut `style`
/// lebar batang grafik dan gaya indikator bawaan htmx).
pub const CSP: &str = "default-src 'self'; script-src 'self'; \
style-src 'self' 'unsafe-inline'; img-src 'self' data:; \
frame-ancestors 'none'; form-action 'self'";

/// Menyusun seluruh rute beserta middleware-nya.
pub fn router(state: AppState) -> Router {
    let file_statis = ServeDir::new(&state.config.static_dir);

    // Mencatat setiap request (metode, path, status, durasi) di level INFO.
    // Header tidak ikut dicatat, sehingga cookie sesi tidak masuk log.
    let trace = TraceLayer::new_for_http()
        .make_span_with(DefaultMakeSpan::new().level(Level::INFO))
        .on_response(DefaultOnResponse::new().level(Level::INFO));

    let router = Router::new()
        // Tahap 1
        .route("/health", get(beranda::health))
        .nest_service("/static", file_statis)
        // Tahap 2
        .route("/", get(beranda::index))
        .route("/login", get(auth::halaman_login).post(auth::proses_login))
        .route("/logout", post(auth::logout))
        .route(
            "/akun/password",
            get(akun::halaman_password).post(akun::ganti_password),
        )
        .route("/dasbor", get(dasbor::index))
        .route("/kasir", get(kasir::layar))
        .route("/pengguna", get(pengguna::daftar).post(pengguna::buat))
        .route("/pengguna/baru", get(pengguna::form_baru))
        .route("/pengguna/{id}/aktif", post(pengguna::atur_aktif))
        .route(
            "/pengguna/{id}/reset-password",
            post(pengguna::reset_password),
        )
        // Tahap 3
        .route("/produk", get(produk::daftar).post(produk::buat))
        .route("/produk/baru", get(produk::form_baru))
        .route("/produk/{id}/ubah", get(produk::form_ubah))
        .route("/produk/{id}", post(produk::ubah))
        .route("/produk/{id}/aktif", post(produk::atur_aktif))
        .route("/kategori", get(kategori::daftar).post(kategori::buat))
        .route("/kategori/{id}", post(kategori::ganti_nama))
        .route("/kategori/{id}/hapus", post(kategori::hapus))
        // Tahap 4
        .route(
            "/stok/masuk",
            get(stok::halaman_masuk).post(stok::catat_masuk),
        )
        .route(
            "/stok/penyesuaian",
            get(stok::halaman_penyesuaian).post(stok::catat_penyesuaian),
        )
        .route("/stok/mutasi", get(stok::riwayat))
        .route("/stok/menipis", get(stok::menipis))
        // Tahap 5
        .route("/kasir/cari", get(kasir::cari))
        .route("/kasir/scan", post(kasir::scan))
        .route("/kasir/keranjang", post(kasir::tambah))
        .route("/kasir/keranjang/{produk_id}", post(kasir::ubah_jumlah))
        .route("/kasir/kosongkan", post(kasir::kosongkan))
        .route("/kasir/ringkasan", post(kasir::ringkasan))
        .route("/kasir/bayar", post(kasir::bayar))
        .route("/transaksi/{id}/struk", get(transaksi::struk))
        .route(
            "/pengaturan",
            get(pengaturan::form).post(pengaturan::simpan),
        )
        // Tahap 6
        .route("/transaksi", get(transaksi::daftar))
        .route("/transaksi/{id}", get(transaksi::detail))
        .route("/transaksi/{id}/batal", post(transaksi::batal))
        .route("/laporan/penjualan", get(laporan::penjualan))
        .route("/laporan/penjualan.csv", get(laporan::penjualan_csv))
        .fallback(error::tidak_ditemukan);

    // Setiap `.layer(...)` membungkus semua yang sudah ada sebelumnya, jadi layer
    // terakhir adalah yang paling luar. Urutan dari dalam ke luar:
    //
    // 1. cek Origin          menolak POST dari situs lain
    // 2. batas body 64 KB    menolak request yang terlalu besar (413)
    // 3. timeout 30 detik    menghentikan handler yang terlalu lama (503)
    // 4. penampil error      mengubah error dari 1–3 dan dari handler menjadi
    //                        halaman ramah atau partial htmx
    // 5. header keamanan     ikut terpasang di halaman error
    // 6. trace               mencatat semuanya, termasuk durasi total
    router
        .layer(middleware::from_fn_with_state(
            state.clone(),
            autentikasi::cek_origin,
        ))
        .layer(RequestBodyLimitLayer::new(MAKS_BODY))
        .layer(TimeoutLayer::with_status_code(
            error::STATUS_TIMEOUT,
            BATAS_WAKTU,
        ))
        .layer(middleware::from_fn(error::tampilkan_error))
        .layer(SetResponseHeaderLayer::overriding(
            header::CONTENT_SECURITY_POLICY,
            HeaderValue::from_static(CSP),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::X_CONTENT_TYPE_OPTIONS,
            HeaderValue::from_static("nosniff"),
        ))
        .layer(SetResponseHeaderLayer::overriding(
            header::REFERRER_POLICY,
            HeaderValue::from_static("same-origin"),
        ))
        .layer(trace)
        .with_state(state)
}
