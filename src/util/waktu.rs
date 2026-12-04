//! Konversi dan format waktu.
//!
//! Waktu disimpan di database dalam UTC (`TIMESTAMPTZ`), lalu dikonversi ke
//! zona waktu toko hanya saat ditampilkan atau dikelompokkan per hari.
//! Filter rentang tanggal (yang diisi pengguna dalam tanggal lokal toko)
//! dikonversi menjadi batas UTC di sini, sebelum dikirim ke SQL.

use chrono::{DateTime, Datelike, NaiveDate, NaiveTime, TimeDelta, TimeZone, Utc};
use chrono_tz::Tz;

/// Mengubah waktu UTC ke zona waktu toko, siap dikirim ke template.
pub fn ke_zona_toko(waktu: DateTime<Utc>, zona: Tz) -> DateTime<Tz> {
    waktu.with_timezone(&zona)
}

/// Format tampilan standar aplikasi, misalnya `04/12/2026 08:37`.
pub fn format_tanggal(waktu: &DateTime<Tz>) -> String {
    waktu.format("%d/%m/%Y %H:%M").to_string()
}

/// Format tanggal saja, misalnya `04/12/2026`.
pub fn format_tanggal_saja(tanggal: &NaiveDate) -> String {
    tanggal.format("%d/%m/%Y").to_string()
}

/// Tanggal hari ini menurut zona waktu toko.
pub fn hari_ini(sekarang: DateTime<Utc>, zona: Tz) -> NaiveDate {
    sekarang.with_timezone(&zona).date_naive()
}

/// Tanggal pertama bulan yang memuat `tanggal`.
pub fn awal_bulan(tanggal: NaiveDate) -> NaiveDate {
    tanggal.with_day(1).unwrap_or(tanggal)
}

/// Membaca tanggal dari input HTML `type="date"` (`YYYY-MM-DD`).
pub fn parse_tanggal(teks: &str) -> Option<NaiveDate> {
    NaiveDate::parse_from_str(teks.trim(), "%Y-%m-%d").ok()
}

/// Waktu UTC saat hari `tanggal` dimulai (pukul 00.00) di zona waktu toko.
///
/// Contoh: 4 Desember 2026 pukul 00.00 WIB sama dengan 3 Desember 17.00 UTC.
pub fn awal_hari_utc(tanggal: NaiveDate, zona: Tz) -> DateTime<Utc> {
    let tengah_malam = tanggal.and_time(NaiveTime::MIN);
    // `from_local_datetime` bisa memberi nol, satu, atau dua hasil karena
    // pergantian jam musim panas (DST). Indonesia tidak memakai DST, tetapi
    // kita tetap menangani semua kemungkinan tanpa `unwrap()`.
    match zona.from_local_datetime(&tengah_malam).earliest() {
        Some(waktu) => waktu.with_timezone(&Utc),
        None => tengah_malam.and_utc(),
    }
}

/// Batas UTC untuk rentang tanggal lokal `dari`..=`sampai`.
///
/// Batas akhir bersifat eksklusif (awal hari setelah `sampai`), sehingga SQL-nya
/// `dibuat_pada >= awal AND dibuat_pada < akhir`.
pub fn rentang_utc(dari: NaiveDate, sampai: NaiveDate, zona: Tz) -> (DateTime<Utc>, DateTime<Utc>) {
    let besok = sampai + TimeDelta::days(1);
    (awal_hari_utc(dari, zona), awal_hari_utc(besok, zona))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono_tz::Asia::Jakarta;

    #[test]
    fn utc_dikonversi_ke_wib_saat_ditampilkan() {
        // 17.30 UTC tanggal 3 sama dengan 00.30 WIB tanggal 4.
        let utc = Utc.with_ymd_and_hms(2026, 12, 3, 17, 30, 0).unwrap();
        let wib = ke_zona_toko(utc, Jakarta);
        assert_eq!(format_tanggal(&wib), "04/12/2026 00:30");
        assert_eq!(
            hari_ini(utc, Jakarta),
            NaiveDate::from_ymd_opt(2026, 12, 4).unwrap()
        );
    }

    #[test]
    fn rentang_tanggal_lokal_menjadi_batas_utc() {
        let tanggal = NaiveDate::from_ymd_opt(2026, 12, 4).unwrap();
        let (awal, akhir) = rentang_utc(tanggal, tanggal, Jakarta);
        assert_eq!(awal, Utc.with_ymd_and_hms(2026, 12, 3, 17, 0, 0).unwrap());
        assert_eq!(akhir, Utc.with_ymd_and_hms(2026, 12, 4, 17, 0, 0).unwrap());

        let wita = "Asia/Makassar".parse::<Tz>().unwrap();
        let (awal_wita, _) = rentang_utc(tanggal, tanggal, wita);
        assert_eq!(
            awal_wita,
            Utc.with_ymd_and_hms(2026, 12, 3, 16, 0, 0).unwrap()
        );
    }

    #[test]
    fn parse_tanggal_dari_input_html() {
        assert_eq!(
            parse_tanggal("2026-12-04"),
            NaiveDate::from_ymd_opt(2026, 12, 4)
        );
        assert_eq!(parse_tanggal("04/12/2026"), None);
        assert_eq!(parse_tanggal(""), None);
        let tanggal = NaiveDate::from_ymd_opt(2026, 12, 24).unwrap();
        assert_eq!(
            awal_bulan(tanggal),
            NaiveDate::from_ymd_opt(2026, 12, 1).unwrap()
        );
    }
}
