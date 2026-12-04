//! Struct data dan enum yang dipakai lapisan `routes` dan `services`.

pub mod keranjang;
pub mod laporan;
pub mod pengaturan;
pub mod pengguna;
pub mod produk;
pub mod stok;
pub mod transaksi;

/// Jumlah baris per halaman untuk daftar panjang.
pub const BARIS_PER_HALAMAN: i64 = 50;

/// Batas atas harga satuan (Rp1 miliar). Dengan batas jumlah item, perkalian
/// harga × jumlah tetap jauh di bawah batas `i64`.
pub const MAKS_HARGA: i64 = 1_000_000_000;

/// Batas atas stok dan jumlah item dalam satu kali input.
pub const MAKS_STOK: i32 = 1_000_000;

/// Batas atas nominal diskon dan uang dibayar (Rp1 triliun).
pub const MAKS_NOMINAL: i64 = 1_000_000_000_000;

/// Error saat teks dari database atau form tidak cocok dengan varian enum mana pun.
#[derive(Debug, thiserror::Error)]
#[error("nilai tidak dikenal: {0}")]
pub struct NilaiTidakDikenal(pub String);

/// Satu halaman hasil dari daftar panjang.
///
/// `T` adalah parameter *generic*: struct yang sama dipakai untuk halaman
/// produk, mutasi stok, maupun transaksi.
#[derive(Debug, Clone)]
pub struct Halaman<T> {
    pub isi: Vec<T>,
    pub hal: i64,
    pub ada_berikutnya: bool,
}

impl<T> Halaman<T> {
    /// Membentuk halaman dari hasil query yang mengambil satu baris lebih banyak
    /// dari `BARIS_PER_HALAMAN`. Baris ekstra itu hanya penanda bahwa masih ada
    /// halaman berikutnya, jadi dibuang.
    pub fn dari_baris(mut isi: Vec<T>, hal: i64) -> Halaman<T> {
        let batas = BARIS_PER_HALAMAN as usize;
        let ada_berikutnya = isi.len() > batas;
        isi.truncate(batas);
        Halaman {
            isi,
            hal,
            ada_berikutnya,
        }
    }
}

/// `OFFSET` SQL untuk nomor halaman tertentu (dimulai dari 1).
pub fn offset_halaman(hal: i64) -> i64 {
    (hal.max(1) - 1) * BARIS_PER_HALAMAN
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn halaman_membuang_baris_penanda() {
        let isi: Vec<i64> = (0..51).collect();
        let halaman = Halaman::dari_baris(isi, 1);
        assert_eq!(halaman.isi.len(), 50);
        assert!(halaman.ada_berikutnya);

        let sedikit = Halaman::dari_baris(vec![1, 2, 3], 2);
        assert!(!sedikit.ada_berikutnya);
        assert_eq!(offset_halaman(2), 50);
    }
}
