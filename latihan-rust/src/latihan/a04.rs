//! Latihan bab A4: ownership. Panduan: docs/panduan/A04-ownership.md
//!
//! Jalankan `cargo test a04`.

/// Tambahkan " (<satuan>)" di akhir `nama`, dengan mengubah `String` yang
/// dipinjam secara langsung. Contoh: "Gula" dengan "kg" menjadi "Gula (kg)".
///
/// Petunjuk: `nama.push_str(...)`.
pub fn tambah_satuan(nama: &mut String, satuan: &str) {
    todo!()
}

/// Kata pertama dari `teks`, yaitu bagian sebelum spasi pertama. Jika tidak
/// ada spasi, kembalikan seluruh teks.
///
/// Hasilnya harus berupa slice dari `teks` itu sendiri, bukan `String` baru.
/// Petunjuk: `teks.find(' ')` mengembalikan posisi spasi pertama (`Option<usize>`).
pub fn kata_pertama(teks: &str) -> &str {
    todo!()
}

/// Gabungkan `depan` dan `belakang` dengan satu spasi di antaranya.
///
/// Fungsi ini *memiliki* `depan` (dipindahkan ke sini), jadi boleh mengubahnya
/// lalu mengembalikannya tanpa membuat `String` baru.
pub fn gabung_nama(depan: String, belakang: &str) -> String {
    todo!()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "solusi"))]
    use super::*;
    #[cfg(feature = "solusi")]
    use crate::solusi::a04::*;

    #[test]
    fn satuan_ditambahkan_ke_string_yang_sama() {
        let mut nama = String::from("Gula");
        tambah_satuan(&mut nama, "kg");
        assert_eq!(nama, "Gula (kg)");
    }

    #[test]
    fn kata_pertama_adalah_slice() {
        let teks = String::from("Mi instan goreng");
        let kata = kata_pertama(&teks);
        assert_eq!(kata, "Mi");
        // Slice menunjuk ke awal teks yang sama, bukan salinan.
        assert_eq!(kata.as_ptr(), teks.as_ptr());
        assert_eq!(kata_pertama("Teh"), "Teh");
        assert_eq!(kata_pertama(""), "");
    }

    #[test]
    fn gabung_dua_nama() {
        let depan = String::from("Siti");
        assert_eq!(gabung_nama(depan, "Aminah"), "Siti Aminah");
    }
}
