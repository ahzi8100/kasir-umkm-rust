//! Konversi dan format waktu.
//!
//! Waktu disimpan di database dalam UTC (`TIMESTAMPTZ`), lalu dikonversi ke
//! zona waktu toko hanya saat ditampilkan atau dikelompokkan per hari.

use chrono::{DateTime, Utc};
use chrono_tz::Tz;

/// Mengubah waktu UTC ke zona waktu toko, siap dikirim ke template.
pub fn ke_zona_toko(waktu: DateTime<Utc>, zona: Tz) -> DateTime<Tz> {
    waktu.with_timezone(&zona)
}

/// Format tampilan standar aplikasi, misalnya `04/12/2026 08:37`.
pub fn format_tanggal(waktu: &DateTime<Tz>) -> String {
    waktu.format("%d/%m/%Y %H:%M").to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::TimeZone;

    #[test]
    fn utc_dikonversi_ke_wib_saat_ditampilkan() {
        // 17.30 UTC tanggal 3 sama dengan 00.30 WIB tanggal 4.
        let utc = Utc.with_ymd_and_hms(2026, 12, 3, 17, 30, 0).unwrap();
        let wib = ke_zona_toko(utc, chrono_tz::Asia::Jakarta);
        assert_eq!(format_tanggal(&wib), "04/12/2026 00:30");
    }
}
