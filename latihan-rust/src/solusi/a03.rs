//! Jawaban latihan A3.

pub fn status_stok(stok: i32, minimum: i32) -> &'static str {
    if stok <= 0 {
        "habis"
    } else if stok <= minimum {
        "menipis"
    } else {
        "aman"
    }
}

pub fn jumlah_sampai(n: u32) -> u32 {
    let mut jumlah = 0;
    for i in 1..=n {
        jumlah += i;
    }
    jumlah
}

pub fn nama_metode(kode: u8) -> &'static str {
    match kode {
        1 => "Tunai",
        2 => "QRIS",
        3 => "Transfer",
        4 => "Debit",
        _ => "Tidak dikenal",
    }
}
