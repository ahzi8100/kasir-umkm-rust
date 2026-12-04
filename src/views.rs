//! Bantuan merender template Askama, data layout bersama, dan filter kustom.

use askama::Template;
use axum::http::HeaderMap;
use axum::response::Html;

use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;

/// Merender template menjadi HTML yang siap dikirim axum.
///
/// `impl Template` berarti "tipe apa pun yang mengimplementasikan trait
/// `Template`". Setiap struct halaman punya tipe berbeda, dan satu fungsi ini
/// bisa merender semuanya.
pub fn render(template: &impl Template) -> Result<Html<String>, AppError> {
    Ok(Html(template.render()?))
}

/// `true` jika request dikirim oleh htmx (punya header `HX-Request`).
///
/// Saat pengguna menekan tombol Back dan halaman tidak ada di cache, htmx
/// meminta halaman penuh dengan header `HX-History-Restore-Request`.
/// Request seperti itu harus dijawab dengan halaman penuh, bukan partial.
pub fn adalah_htmx(headers: &HeaderMap) -> bool {
    headers.contains_key("hx-request") && !headers.contains_key("hx-history-restore-request")
}

/// Pesan singkat yang tampil di atas halaman.
#[derive(Debug, Clone)]
pub struct Pesan {
    /// `sukses` atau `gagal`, dipakai sebagai nama kelas CSS.
    pub jenis: &'static str,
    pub teks: &'static str,
}

/// Memetakan kode `?pesan=<kode>` ke teks tetap.
///
/// Teks tidak pernah diambil langsung dari URL, supaya orang lain tidak bisa
/// membuat tautan yang menampilkan pesan palsu di aplikasi kita.
pub fn pesan_dari_kode(kode: &str) -> Option<Pesan> {
    let sukses = |teks| {
        Some(Pesan {
            jenis: "sukses",
            teks,
        })
    };
    match kode {
        "keluar" => sukses("Anda sudah keluar."),
        "password-diganti" => sukses("Password berhasil diganti."),
        "pengguna-dibuat" => sukses("Akun berhasil dibuat."),
        "status-pengguna" => sukses("Status akun berhasil diperbarui."),
        "password-direset" => sukses("Password akun berhasil diatur ulang."),
        "produk-dibuat" => sukses("Produk berhasil ditambahkan."),
        "produk-diubah" => sukses("Produk berhasil diperbarui."),
        "status-produk" => sukses("Status produk berhasil diperbarui."),
        "kategori-dibuat" => sukses("Kategori berhasil ditambahkan."),
        "kategori-diubah" => sukses("Nama kategori berhasil diganti."),
        "kategori-dihapus" => sukses("Kategori dihapus. Produknya kini tanpa kategori."),
        "stok-masuk" => sukses("Barang masuk berhasil dicatat."),
        "stok-disesuaikan" => sukses("Stok berhasil disesuaikan."),
        "stok-sama" => sukses("Stok fisik sama dengan stok sistem; tidak ada perubahan."),
        "pengaturan-disimpan" => sukses("Pengaturan toko berhasil disimpan."),
        "transaksi-dibatalkan" => sukses("Transaksi berhasil dibatalkan dan stok dikembalikan."),
        _ => None,
    }
}

/// Data yang dibutuhkan `base.html` dan `nav.html` di setiap halaman.
pub struct Layout {
    pub judul: String,
    /// Pengguna yang sedang login; `None` di halaman login dan halaman error.
    pub pengguna: Option<PenggunaLogin>,
    /// Nama menu yang sedang aktif, misalnya `produk`, untuk menandai navigasi.
    pub menu: &'static str,
    pub pesan: Option<Pesan>,
}

impl Layout {
    /// Layout untuk halaman milik pengguna yang sudah login.
    pub fn baru(judul: impl Into<String>, menu: &'static str, pengguna: &PenggunaLogin) -> Layout {
        Layout {
            judul: judul.into(),
            pengguna: Some(pengguna.clone()),
            menu,
            pesan: None,
        }
    }

    /// Layout tanpa pengguna, misalnya untuk halaman login dan halaman error.
    pub fn tamu(judul: impl Into<String>) -> Layout {
        Layout {
            judul: judul.into(),
            pengguna: None,
            menu: "",
            pesan: None,
        }
    }

    /// Menambahkan pesan dari kode `?pesan=`, jika kodenya dikenal.
    pub fn dengan_pesan(mut self, kode: Option<&str>) -> Layout {
        self.pesan = kode.and_then(pesan_dari_kode);
        self
    }

    /// Menambahkan pesan gagal dengan teks tetap.
    pub fn dengan_pesan_gagal(mut self, teks: &'static str) -> Layout {
        self.pesan = Some(Pesan {
            jenis: "gagal",
            teks,
        });
        self
    }
}

/// Parameter `?pesan=<kode>` yang dibaca halaman setelah redirect.
#[derive(Debug, Default, serde::Deserialize)]
pub struct ParamPesan {
    pub pesan: Option<String>,
}

/// Filter kustom Askama.
///
/// Askama mencari filter kustom di modul bernama `filters` yang terlihat dari
/// tempat struct template didefinisikan. Karena itu setiap file `routes/*.rs`
/// yang templatenya memakai filter menulis `use crate::views::filters;`.
pub mod filters {
    use std::borrow::Borrow;

    use chrono::DateTime;
    use chrono_tz::Tz;

    use crate::util::rupiah::format_rupiah;
    use crate::util::waktu::format_tanggal;

    /// `{{ harga|rupiah }}` menampilkan `12500` sebagai `Rp12.500`.
    ///
    /// `Borrow<i64>` membuat filter ini menerima `i64` maupun `&i64`,
    /// karena Askama kadang meneruskan nilai dan kadang referensinya.
    #[askama::filter_fn]
    pub fn rupiah<T: Borrow<i64>>(nilai: T, _: &dyn askama::Values) -> askama::Result<String> {
        Ok(format_rupiah(*nilai.borrow()))
    }

    /// `{{ waktu|tanggal }}` menampilkan waktu sebagai `04/12/2026 08:37`.
    #[askama::filter_fn]
    pub fn tanggal<T: Borrow<DateTime<Tz>>>(
        nilai: T,
        _: &dyn askama::Values,
    ) -> askama::Result<String> {
        Ok(format_tanggal(nilai.borrow()))
    }
}
