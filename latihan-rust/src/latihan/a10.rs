//! Latihan bab A10: lifetime. Panduan: docs/panduan/A10-lifetime.md
//!
//! Jalankan `cargo test a10`. Tanda tangan fungsinya sudah lengkap dengan
//! lifetime; pelajari mengapa bentuknya begitu, lalu isi badannya.

/// Teks yang lebih panjang (dihitung per karakter). Jika sama panjang,
/// kembalikan `a`.
///
/// `'a` menyatakan: hasilnya meminjam dari `a` atau `b`, jadi hasil itu hanya
/// boleh dipakai selama keduanya masih hidup.
pub fn lebih_panjang<'a>(a: &'a str, b: &'a str) -> &'a str {
    todo!()
}

/// Catatan yang meminjam teks milik orang lain. Struct ini tidak boleh hidup
/// lebih lama dari teks yang dipinjamnya.
pub struct Catatan<'a> {
    pub teks: &'a str,
}

impl<'a> Catatan<'a> {
    /// Kata-kata dalam catatan (dipisah spasi), sebagai slice dari teks aslinya.
    ///
    /// Petunjuk: `self.teks.split_whitespace().collect()`.
    pub fn kata(&self) -> Vec<&'a str> {
        todo!()
    }
}

/// Nama satuan dari kodenya: "pcs" → "buah", "kg" → "kilogram",
/// "ltr" → "liter", lainnya → "lainnya".
///
/// Hasilnya `&'static str`: teksnya tertanam di program, jadi hidup selamanya
/// dan tidak meminjam dari `kode`.
pub fn nama_satuan(kode: &str) -> &'static str {
    todo!()
}

#[cfg(test)]
mod tests {
    #[cfg(not(feature = "solusi"))]
    use super::*;
    #[cfg(feature = "solusi")]
    use crate::solusi::a10::*;

    #[test]
    fn lebih_panjang_dari_dua_pinjaman() {
        assert_eq!(lebih_panjang("Teh", "Kopi susu"), "Kopi susu");
        assert_eq!(lebih_panjang("Gula", "Teh"), "Gula");
        assert_eq!(lebih_panjang("abc", "xyz"), "abc");
    }

    #[test]
    fn kata_meminjam_dari_teks_asli() {
        let teks = String::from("beli gula  dua kilo");
        let catatan = Catatan { teks: &teks };
        let kata = catatan.kata();
        assert_eq!(kata, vec!["beli", "gula", "dua", "kilo"]);
        // Setiap kata menunjuk ke dalam `teks`, bukan salinan.
        assert_eq!(kata[0].as_ptr(), teks.as_ptr());
    }

    #[test]
    fn nama_satuan_static() {
        let nama: &'static str = {
            let kode = String::from("kg");
            nama_satuan(&kode)
            // `kode` dibuang di sini, tetapi `nama` tetap sah karena 'static.
        };
        assert_eq!(nama, "kilogram");
        assert_eq!(nama_satuan("pcs"), "buah");
        assert_eq!(nama_satuan("ltr"), "liter");
        assert_eq!(nama_satuan("dus"), "lainnya");
    }
}
