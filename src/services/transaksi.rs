//! Pembayaran (checkout) dan pembacaan transaksi.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;
use sqlx::PgPool;

use crate::error::AppError;
use crate::models::pengguna::PenggunaLogin;
use crate::models::stok::JenisMutasi;
use crate::models::transaksi::{
    MetodeBayar, StatusTransaksi, Transaksi, TransaksiItem, format_nomor,
};
use crate::models::{BARIS_PER_HALAMAN, Halaman, offset_halaman};
use crate::services::stok;
use crate::util::rupiah::format_rupiah;
use crate::util::waktu;

/// Isian pembayaran dari kasir, sudah dalam bentuk angka.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputBayar {
    pub diskon: i64,
    pub metode_bayar: MetodeBayar,
    /// Uang yang diserahkan pelanggan; hanya dipakai untuk metode tunai.
    pub dibayar: Option<i64>,
}

/// Hasil hitung pembayaran yang sudah lolos semua aturan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Pembayaran {
    pub subtotal: i64,
    pub diskon: i64,
    pub total: i64,
    pub dibayar: i64,
    pub kembalian: i64,
}

/// Menghitung total dan kembalian sesuai aturan pembayaran (bagian 8.3).
///
/// Fungsi ini murni: tidak menyentuh database dan tidak tahu jam berapa
/// sekarang, sehingga mudah dites dan dipakai ulang oleh panel ringkasan.
pub fn hitung_pembayaran(subtotal: i64, input: &InputBayar) -> Result<Pembayaran, AppError> {
    if input.diskon < 0 {
        return Err(AppError::Validasi("Diskon tidak boleh negatif".to_string()));
    }
    if input.diskon > subtotal {
        return Err(AppError::Validasi(
            "Diskon tidak boleh melebihi subtotal".to_string(),
        ));
    }
    let total = subtotal
        .checked_sub(input.diskon)
        .ok_or_else(|| AppError::Validasi("Total tidak valid".to_string()))?;

    let (dibayar, kembalian) = match input.metode_bayar {
        MetodeBayar::Tunai => {
            let dibayar = input
                .dibayar
                .ok_or_else(|| AppError::Validasi("Isi jumlah uang yang dibayar".to_string()))?;
            if dibayar < total {
                return Err(AppError::Validasi(format!(
                    "Uang dibayar kurang {}",
                    format_rupiah(total - dibayar)
                )));
            }
            (dibayar, dibayar - total)
        }
        // Non-tunai: pelanggan membayar tepat sebesar total.
        MetodeBayar::Qris | MetodeBayar::Transfer | MetodeBayar::Debit => (total, 0),
    };

    Ok(Pembayaran {
        subtotal,
        diskon: input.diskon,
        total,
        dibayar,
        kembalian,
    })
}

/// Item keranjang yang dikunci saat bayar, dengan harga jual dan harga beli terkini.
#[derive(Debug, sqlx::FromRow)]
struct ItemBayar {
    produk_id: i64,
    nama: String,
    harga_jual: i64,
    harga_beli: i64,
    stok: i32,
    aktif: bool,
    jumlah: i32,
}

fn total_terlalu_besar() -> AppError {
    AppError::Validasi("Total belanja terlalu besar".to_string())
}

/// Membuat transaksi dari isi keranjang kasir, dalam satu transaksi database.
///
/// Jika satu langkah gagal, fungsi kembali lebih awal lewat `?` dan `tx`
/// di-drop tanpa `commit()`, sehingga semua perubahan dibatalkan (rollback):
/// tidak ada transaksi setengah jadi, dan stok tetap utuh.
pub async fn bayar(
    db: &PgPool,
    kasir_id: i64,
    input: &InputBayar,
    sekarang: DateTime<Utc>,
    zona: Tz,
) -> Result<i64, AppError> {
    let mut tx = db.begin().await?;

    // 1. Ambil dan kunci item keranjang beserta produknya, urut menurut id
    //    produk. Urutan yang sama untuk semua kasir mencegah deadlock. Baris
    //    keranjang ikut dikunci: jika tombol Bayar terkirim dua kali, request
    //    kedua menunggu, lalu mendapati keranjang sudah kosong.
    let daftar = sqlx::query_as::<_, ItemBayar>(
        "SELECT k.produk_id, p.nama, p.harga_jual, p.harga_beli, p.stok, p.aktif, k.jumlah
         FROM keranjang_item k
         JOIN produk p ON p.id = k.produk_id
         WHERE k.pengguna_id = $1
         ORDER BY p.id
         FOR UPDATE",
    )
    .bind(kasir_id)
    .fetch_all(&mut *tx)
    .await?;

    // 2. Validasi, dengan pesan yang menyebut produknya.
    if daftar.is_empty() {
        return Err(AppError::Validasi("Keranjang masih kosong".to_string()));
    }
    for item in &daftar {
        if !item.aktif {
            return Err(AppError::Validasi(format!(
                "{} sudah tidak dijual. Hapus dari keranjang.",
                item.nama
            )));
        }
        if item.stok < item.jumlah {
            return Err(AppError::Konflik(format!(
                "Stok {} tidak cukup (tersisa {})",
                item.nama, item.stok
            )));
        }
    }

    // 3. Hitung subtotal per item, subtotal, total, dan kembalian.
    let mut subtotal_item = Vec::with_capacity(daftar.len());
    let mut subtotal: i64 = 0;
    for item in &daftar {
        let nilai = item
            .harga_jual
            .checked_mul(i64::from(item.jumlah))
            .ok_or_else(total_terlalu_besar)?;
        subtotal = subtotal
            .checked_add(nilai)
            .ok_or_else(total_terlalu_besar)?;
        subtotal_item.push(nilai);
    }
    let bayar = hitung_pembayaran(subtotal, input)?;

    // 4. Ambil id lebih dulu agar nomor transaksi bisa memuat id itu.
    let id: i64 = sqlx::query_scalar("SELECT nextval('transaksi_id_seq')")
        .fetch_one(&mut *tx)
        .await?;
    let nomor = format_nomor(id, waktu::hari_ini(sekarang, zona));
    sqlx::query(
        "INSERT INTO transaksi
             (id, nomor, kasir_id, subtotal, diskon, total, metode_bayar, dibayar, kembalian, dibuat_pada)
         VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10)",
    )
    .bind(id)
    .bind(&nomor)
    .bind(kasir_id)
    .bind(bayar.subtotal)
    .bind(bayar.diskon)
    .bind(bayar.total)
    .bind(input.metode_bayar.as_str())
    .bind(bayar.dibayar)
    .bind(bayar.kembalian)
    .bind(sekarang)
    .execute(&mut *tx)
    .await?;

    // 5 dan 6. Simpan item dengan salinan nama dan harga, lalu kurangi stok.
    for (item, nilai) in daftar.iter().zip(subtotal_item) {
        sqlx::query(
            "INSERT INTO transaksi_item
                 (transaksi_id, produk_id, nama_produk, harga_satuan, harga_beli_satuan, jumlah, subtotal)
             VALUES ($1, $2, $3, $4, $5, $6, $7)",
        )
        .bind(id)
        .bind(item.produk_id)
        .bind(&item.nama)
        .bind(item.harga_jual)
        .bind(item.harga_beli)
        .bind(item.jumlah)
        .bind(nilai)
        .execute(&mut *tx)
        .await?;

        stok::ubah_stok(
            &mut tx,
            item.produk_id,
            -item.jumlah,
            JenisMutasi::Penjualan,
            Some(id),
            kasir_id,
            &nomor,
        )
        .await?;
    }

    // 7. Kosongkan keranjang.
    sqlx::query("DELETE FROM keranjang_item WHERE pengguna_id = $1")
        .bind(kasir_id)
        .execute(&mut *tx)
        .await?;

    // 8. Commit: baru di titik ini semua perubahan terlihat oleh orang lain.
    tx.commit().await?;
    Ok(id)
}

/// Mengambil transaksi yang boleh dilihat `pengguna`.
///
/// Kasir hanya boleh melihat transaksinya sendiri. Transaksi milik orang lain
/// dilaporkan sebagai `TidakDitemukan` (404), bukan `Terlarang` (403), agar
/// keberadaan transaksi itu tidak bocor.
pub async fn ambil(db: &PgPool, id: i64, pengguna: &PenggunaLogin) -> Result<Transaksi, AppError> {
    let transaksi = sqlx::query_as::<_, Transaksi>(
        "SELECT t.*, k.nama AS nama_kasir, b.nama AS nama_pembatal
         FROM transaksi t
         JOIN pengguna k ON k.id = t.kasir_id
         LEFT JOIN pengguna b ON b.id = t.dibatalkan_oleh
         WHERE t.id = $1",
    )
    .bind(id)
    .fetch_optional(db)
    .await?
    .ok_or(AppError::TidakDitemukan)?;

    if !pengguna.adalah_pemilik() && transaksi.kasir_id != pengguna.id {
        return Err(AppError::TidakDitemukan);
    }
    Ok(transaksi)
}

/// Item sebuah transaksi, sesuai urutan saat disimpan.
pub async fn item(db: &PgPool, transaksi_id: i64) -> Result<Vec<TransaksiItem>, AppError> {
    let daftar = sqlx::query_as::<_, TransaksiItem>(
        "SELECT id, transaksi_id, produk_id, nama_produk, harga_satuan, harga_beli_satuan, jumlah, subtotal
         FROM transaksi_item
         WHERE transaksi_id = $1
         ORDER BY id",
    )
    .bind(transaksi_id)
    .fetch_all(db)
    .await?;
    Ok(daftar)
}

/// Kriteria riwayat transaksi. Batas waktu dalam UTC; `sampai` eksklusif.
#[derive(Debug, Clone, Default)]
pub struct FilterTransaksi {
    pub dari: Option<DateTime<Utc>>,
    pub sampai: Option<DateTime<Utc>>,
    pub kasir_id: Option<i64>,
    pub status: Option<StatusTransaksi>,
}

/// Riwayat transaksi terbaru lebih dulu, 50 baris per halaman.
///
/// Untuk kasir, filter kasir selalu dipaksa menjadi dirinya sendiri, apa pun
/// isi `filter.kasir_id`. Aturan ini ada di service, bukan hanya di tampilan.
pub async fn daftar(
    db: &PgPool,
    filter: &FilterTransaksi,
    pelihat: &PenggunaLogin,
    hal: i64,
) -> Result<Halaman<Transaksi>, AppError> {
    let kasir_id = if pelihat.adalah_pemilik() {
        filter.kasir_id
    } else {
        Some(pelihat.id)
    };
    let baris = sqlx::query_as::<_, Transaksi>(
        "SELECT t.*, k.nama AS nama_kasir, b.nama AS nama_pembatal
         FROM transaksi t
         JOIN pengguna k ON k.id = t.kasir_id
         LEFT JOIN pengguna b ON b.id = t.dibatalkan_oleh
         WHERE ($1::timestamptz IS NULL OR t.dibuat_pada >= $1)
           AND ($2::timestamptz IS NULL OR t.dibuat_pada < $2)
           AND ($3::bigint IS NULL OR t.kasir_id = $3)
           AND ($4::text IS NULL OR t.status = $4)
         ORDER BY t.dibuat_pada DESC, t.id DESC
         LIMIT $5 OFFSET $6",
    )
    .bind(filter.dari)
    .bind(filter.sampai)
    .bind(kasir_id)
    .bind(filter.status.map(|s| s.as_str()))
    .bind(BARIS_PER_HALAMAN + 1)
    .bind(offset_halaman(hal))
    .fetch_all(db)
    .await?;
    Ok(Halaman::dari_baris(baris, hal))
}

/// Membatalkan transaksi dan mengembalikan stok barangnya (bagian 8.4).
///
/// Hanya pemilik yang boleh membatalkan. Baris transaksi dikunci dengan
/// `FOR UPDATE`, sehingga dua pembatalan bersamaan tidak bisa sama-sama lolos
/// pemeriksaan status; yang kedua mendapat `Konflik` dan stok tidak bertambah lagi.
pub async fn batalkan(
    db: &PgPool,
    id: i64,
    alasan: &str,
    pelaku: &PenggunaLogin,
    sekarang: DateTime<Utc>,
) -> Result<(), AppError> {
    if !pelaku.adalah_pemilik() {
        return Err(AppError::Terlarang);
    }
    let alasan = alasan.trim();
    if alasan.is_empty() {
        return Err(AppError::Validasi(
            "Alasan pembatalan wajib diisi".to_string(),
        ));
    }

    let mut tx = db.begin().await?;
    let status: String =
        sqlx::query_scalar("SELECT status FROM transaksi WHERE id = $1 FOR UPDATE")
            .bind(id)
            .fetch_optional(&mut *tx)
            .await?
            .ok_or(AppError::TidakDitemukan)?;
    if status != StatusTransaksi::Selesai.as_str() {
        return Err(AppError::Konflik(
            "Transaksi ini sudah dibatalkan".to_string(),
        ));
    }

    sqlx::query(
        "UPDATE transaksi
         SET status = 'batal', alasan_batal = $2, dibatalkan_oleh = $3, dibatalkan_pada = $4
         WHERE id = $1",
    )
    .bind(id)
    .bind(alasan)
    .bind(pelaku.id)
    .bind(sekarang)
    .execute(&mut *tx)
    .await?;

    // Urut menurut produk_id, sama seperti `bayar`, agar tidak deadlock.
    let item: Vec<(i64, i32)> = sqlx::query_as(
        "SELECT produk_id, jumlah FROM transaksi_item WHERE transaksi_id = $1 ORDER BY produk_id, id",
    )
    .bind(id)
    .fetch_all(&mut *tx)
    .await?;
    for (produk_id, jumlah) in item {
        stok::ubah_stok(
            &mut tx,
            produk_id,
            jumlah,
            JenisMutasi::Pembatalan,
            Some(id),
            pelaku.id,
            alasan,
        )
        .await?;
    }

    tx.commit().await?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn input(diskon: i64, metode_bayar: MetodeBayar, dibayar: Option<i64>) -> InputBayar {
        InputBayar {
            diskon,
            metode_bayar,
            dibayar,
        }
    }

    #[test]
    fn tunai_menghitung_kembalian() {
        let hasil = hitung_pembayaran(11_000, &input(1_000, MetodeBayar::Tunai, Some(20_000)));
        assert_eq!(
            hasil.unwrap(),
            Pembayaran {
                subtotal: 11_000,
                diskon: 1_000,
                total: 10_000,
                dibayar: 20_000,
                kembalian: 10_000,
            }
        );
        let pas = hitung_pembayaran(11_000, &input(0, MetodeBayar::Tunai, Some(11_000))).unwrap();
        assert_eq!(pas.kembalian, 0);
    }

    #[test]
    fn tunai_kurang_atau_kosong_ditolak() {
        let kurang = hitung_pembayaran(11_000, &input(0, MetodeBayar::Tunai, Some(10_000)));
        assert!(matches!(kurang, Err(AppError::Validasi(p)) if p == "Uang dibayar kurang Rp1.000"));
        let kosong = hitung_pembayaran(11_000, &input(0, MetodeBayar::Tunai, None));
        assert!(matches!(kosong, Err(AppError::Validasi(_))));
    }

    #[test]
    fn non_tunai_dibayar_sama_dengan_total() {
        for metode in [MetodeBayar::Qris, MetodeBayar::Transfer, MetodeBayar::Debit] {
            // Isian dibayar diabaikan untuk non-tunai.
            let hasil = hitung_pembayaran(11_000, &input(500, metode, Some(50_000))).unwrap();
            assert_eq!(
                (hasil.total, hasil.dibayar, hasil.kembalian),
                (10_500, 10_500, 0)
            );
        }
    }

    #[test]
    fn diskon_harus_di_antara_nol_dan_subtotal() {
        let lebih = hitung_pembayaran(11_000, &input(11_001, MetodeBayar::Qris, None));
        assert!(
            matches!(lebih, Err(AppError::Validasi(p)) if p == "Diskon tidak boleh melebihi subtotal")
        );
        let negatif = hitung_pembayaran(11_000, &input(-1, MetodeBayar::Qris, None));
        assert!(negatif.is_err());
        // Diskon penuh boleh: total 0.
        let penuh = hitung_pembayaran(11_000, &input(11_000, MetodeBayar::Tunai, Some(0))).unwrap();
        assert_eq!(penuh.total, 0);
    }
}
