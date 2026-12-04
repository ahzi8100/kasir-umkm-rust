//! Jawaban latihan A2.

pub fn total(harga: i64, jumlah: i64) -> i64 {
    harga * jumlah
}

pub fn tambah_aman(a: i64, b: i64) -> Option<i64> {
    a.checked_add(b)
}

pub fn pecah_ribuan(nominal: i64) -> (i64, i64) {
    (nominal / 1_000, nominal % 1_000)
}
