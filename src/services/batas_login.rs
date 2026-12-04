//! Pembatas login gagal: maksimal 5 kali per username dalam 15 menit.
//!
//! Catatan disimpan di memori, bukan di database. Untuk toko kecil dengan satu
//! server ini cukup; catatan hilang saat server restart, dan itu tidak masalah
//! karena tujuannya hanya memperlambat orang yang menebak-nebak password.
//!
//! Struct ini dipakai bersama oleh banyak request sekaligus, jadi datanya
//! dibungkus `Mutex`: hanya satu request yang boleh mengubahnya pada satu waktu.
//! `AppState` menyimpannya di dalam `Arc` agar semua request memakai objek yang sama.

use std::collections::HashMap;
use std::sync::{Mutex, MutexGuard, PoisonError};

use chrono::{DateTime, TimeDelta, Utc};

/// Banyak percobaan login yang belum berhasil dalam satu jendela waktu.
pub const MAKS_GAGAL: usize = 5;

/// Lebar jendela waktu, dalam menit.
pub const JENDELA_MENIT: i64 = 15;

pub const PESAN_TERBLOKIR: &str = "Terlalu banyak percobaan, coba lagi nanti";

type CatatanGagal = HashMap<String, Vec<DateTime<Utc>>>;

#[derive(Debug, Default)]
pub struct BatasLogin {
    /// Waktu percobaan login yang belum berhasil, per username (huruf kecil).
    gagal: Mutex<CatatanGagal>,
}

impl BatasLogin {
    pub fn baru() -> BatasLogin {
        BatasLogin::default()
    }

    /// Username disamakan seperti saat login, agar "Kasir1" dan "kasir1 "
    /// dihitung sebagai orang yang sama.
    fn kunci(username: &str) -> String {
        username.trim().to_lowercase()
    }

    /// Mengunci catatan. Jika thread lain panic saat memegang kunci, Mutex
    /// menjadi "poisoned"; datanya tetap kita pakai, karena paling buruk hanya
    /// satu catatan gagal yang hilang. Dengan begitu tidak perlu `unwrap()`.
    fn catatan(&self) -> MutexGuard<'_, CatatanGagal> {
        self.gagal.lock().unwrap_or_else(PoisonError::into_inner)
    }

    fn batas_lama(sekarang: DateTime<Utc>) -> DateTime<Utc> {
        sekarang - TimeDelta::minutes(JENDELA_MENIT)
    }

    /// Mencatat satu percobaan login untuk username ini, lalu mengembalikan
    /// `true` jika percobaan itu boleh dilanjutkan ke pemeriksaan password.
    ///
    /// Percobaan dicatat *sebelum* password diperiksa, dan baru dihapus jika
    /// login berhasil ([`BatasLogin::reset`]). Pemeriksaan dan pencatatan terjadi
    /// selama satu kali memegang kunci `Mutex`. Jika keduanya dipisah (periksa
    /// dulu, catat setelah password ternyata salah), 20 request yang datang
    /// bersamaan bisa lolos pemeriksaan semuanya sebelum satu pun tercatat.
    pub fn izinkan(&self, username: &str, sekarang: DateTime<Utc>) -> bool {
        let batas = Self::batas_lama(sekarang);
        let mut catatan = self.catatan();
        let waktu = catatan.entry(Self::kunci(username)).or_default();
        waktu.retain(|w| *w > batas);
        if waktu.len() >= MAKS_GAGAL {
            return false;
        }
        waktu.push(sekarang);
        true
    }

    /// Login berhasil menghapus catatan percobaan username itu.
    pub fn reset(&self, username: &str) {
        self.catatan().remove(&Self::kunci(username));
    }

    /// Membuang catatan yang sudah lewat jendela waktu, agar memori tidak terus
    /// bertambah. Dipanggil tugas latar setiap jam. Mengembalikan sisa username.
    pub fn bersihkan(&self, sekarang: DateTime<Utc>) -> usize {
        let batas = Self::batas_lama(sekarang);
        let mut catatan = self.catatan();
        catatan.retain(|_, waktu| {
            waktu.retain(|w| *w > batas);
            !waktu.is_empty()
        });
        catatan.len()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;
    use std::sync::Arc;

    fn jam(menit: i64) -> DateTime<Utc> {
        Utc.with_ymd_and_hms(2026, 12, 4, 8, 0, 0).unwrap() + TimeDelta::minutes(menit)
    }

    #[test]
    fn ditolak_setelah_lima_percobaan() {
        let batas = BatasLogin::baru();
        for i in 0..5 {
            assert!(batas.izinkan("kasir1", jam(i)), "percobaan ke-{}", i + 1);
        }
        // Huruf besar dan spasi tetap dihitung sebagai username yang sama.
        assert!(!batas.izinkan(" Kasir1 ", jam(5)));
        // Username lain tidak ikut terblokir.
        assert!(batas.izinkan("pemilik", jam(5)));
    }

    #[test]
    fn blokir_berakhir_setelah_15_menit() {
        let batas = BatasLogin::baru();
        for _ in 0..5 {
            batas.izinkan("kasir1", jam(0));
        }
        assert!(!batas.izinkan("kasir1", jam(14)));
        assert!(batas.izinkan("kasir1", jam(15)));
    }

    #[test]
    fn reset_dan_bersihkan() {
        let batas = BatasLogin::baru();
        for _ in 0..5 {
            batas.izinkan("a", jam(0));
        }
        batas.reset("a");
        assert!(batas.izinkan("a", jam(1)));
        batas.izinkan("b", jam(10));
        // Menit 17: percobaan a (menit 1) sudah lewat 15 menit, b (menit 10) belum.
        assert_eq!(batas.bersihkan(jam(17)), 1);
        assert_eq!(batas.bersihkan(jam(30)), 0);
    }

    #[test]
    fn percobaan_bersamaan_tetap_dibatasi() {
        // 20 thread mencoba login bersamaan; hanya 5 yang boleh lanjut.
        let batas = Arc::new(BatasLogin::baru());
        let thread: Vec<_> = (0..20)
            .map(|_| {
                let batas = Arc::clone(&batas);
                std::thread::spawn(move || batas.izinkan("kasir1", jam(0)))
            })
            .collect();
        let diizinkan = thread
            .into_iter()
            .map(|t| t.join().unwrap())
            .filter(|&boleh| boleh)
            .count();
        assert_eq!(diizinkan, MAKS_GAGAL);
    }
}
