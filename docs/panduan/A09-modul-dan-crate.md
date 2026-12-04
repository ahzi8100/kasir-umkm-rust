# A9 — Modul dan crate

**Tujuan:** menata kode ke dalam modul, mengatur apa yang terlihat dari luar
dengan `pub`, dan memakai crate buatan orang lain dari crates.io. Setelah bab ini,
struktur folder `src/` proyek kasir akan terasa masuk akal.

Contoh: `latihan-rust/examples/a09_modul.rs` (`cargo run --example a09_modul`).

## Modul, `pub`, dan privasi

```rust
// latihan-rust/examples/a09_modul.rs
mod uang {
    /// pub: bisa dipakai dari luar modul `uang`.
    pub fn format_rupiah(nominal: i64) -> String {
        format!("Rp{}", pisah_ribuan(nominal))
    }

    /// Tanpa pub: hanya bisa dipakai di dalam modul `uang`.
    fn pisah_ribuan(nominal: i64) -> String {
        // ...
    }

    pub mod pajak {
        /// super: modul induk (`uang`). Modul anak boleh memakai fungsi
        /// privat milik induknya.
        pub fn dengan_ppn(nominal: i64) -> String {
            let total = nominal + nominal * 11 / 100;
            format!("Rp{} (termasuk PPN)", super::pisah_ribuan(total))
        }
    }
}
```

- `mod nama { ... }` membuat modul, semacam folder untuk kode.
- Semuanya **privat** secara bawaan. `pub` membukanya untuk modul lain.
- Modul anak boleh memakai isi privat induknya (`super::pisah_ribuan`), tetapi
  tidak sebaliknya.
- Field struct juga privat secara bawaan; tulis `pub nama: String` agar bisa
  dibaca dari luar.

Mengapa privat secara bawaan? Supaya hanya hal yang memang dimaksudkan untuk
dipakai yang terlihat. Fungsi pembantu seperti `pisah_ribuan` bisa diubah kapan
saja tanpa merusak kode lain.

## `use` dan path

```rust
// latihan-rust/examples/a09_modul.rs
// use membuat nama pendek untuk path yang panjang.
use uang::format_rupiah;
use uang::pajak;

fn main() {
    println!("{}", format_rupiah(1_250_000));
    println!("{}", pajak::dengan_ppn(100_000));
    // println!("{}", uang::pisah_ribuan(5)); // error[E0603]: function `pisah_ribuan` is private
}
```

| Awal path | Arti |
| --- | --- |
| `crate::` | dari akar crate ini (`src/lib.rs` atau `src/main.rs`) |
| `super::` | dari modul induk |
| `self::` | dari modul ini |
| nama crate (`std::`, `axum::`) | dari crate lain |

## Modul dalam file terpisah

Di proyek sungguhan, setiap modul biasanya satu file. `mod uang;` (dengan titik
koma, tanpa kurung kurawal) berarti "isi modul ini ada di file `uang.rs` atau
`uang/mod.rs`".

```text
src/
├── lib.rs           pub mod services;  pub mod models;  ...
├── models/
│   ├── mod.rs       pub mod produk;  pub mod transaksi;  ...
│   └── produk.rs
└── services/
    ├── mod.rs       pub mod produk;  pub mod stok;  ...
    └── stok.rs
```

## Crate dan `Cargo.toml`

**Crate** adalah satu unit kompilasi: sebuah pustaka (*library*, dengan
`src/lib.rs`) atau program (*binary*, dengan `src/main.rs`). Proyek kasir punya
keduanya: `src/lib.rs` berisi seluruh aplikasi, dan `src/main.rs` hanya
menyalakannya. Tes di folder `tests/` memakai pustaka itu dengan
`use kasir_umkm::...`.

Crate dari orang lain dicari di [crates.io](https://crates.io) dan dokumentasinya
dibaca di [docs.rs](https://docs.rs). Menambahkannya:

```bash
cargo add thiserror
cargo add tokio -F full      # -F memilih fitur (features)
```

Perintah itu menulis ke `Cargo.toml`:

```toml
# latihan-rust/Cargo.toml
[dependencies]
thiserror = "2.0.21"
tokio = { version = "1.54.1", features = ["full"] }
```

- `"2.0.21"` berarti "versi 2.0.21 atau yang lebih baru tetapi masih 2.x". Versi
  yang benar-benar terpasang dicatat di `Cargo.lock`.
- `features` menyalakan bagian opsional sebuah crate, agar yang tidak dipakai
  tidak ikut dikompilasi.
- Fitur juga bisa dibuat sendiri. `latihan-rust` punya fitur `solusi`, dan
  `#[cfg(feature = "solusi")]` menyalakan modul jawaban hanya jika fitur itu
  aktif.

`Cargo.lock` sebaiknya di-commit untuk program (seperti aplikasi kasir), agar
semua orang dan server memakai versi dependency yang persis sama.

## Di proyek kasir

- `src/lib.rs`: daftar modul tingkat atas (`auth`, `config`, `error`, `models`,
  `routes`, `services`, `state`, `util`, `views`) dan
  `pub use state::AppState;`, yang membuat `kasir_umkm::AppState` bisa ditulis
  tanpa `state::`.
- `src/routes/mod.rs`: `pub mod kasir;`, `pub mod produk;`, dan seterusnya, satu
  file per fitur.
- Aturan lapisan (`CLAUDE.md`): `routes/` → `services/` → database. Hanya
  `services/` yang menulis SQL. Pembagian modul membuat aturan ini mudah dicek.
- `Cargo.toml` proyek: daftar dependency dengan fiturnya, misalnya
  `axum-extra = { version = "...", features = ["cookie"] }`.
- `tests/common/mod.rs`: modul pembantu tes, dipakai dengan `mod common;` di
  setiap file tes.

## Latihan

Di `latihan-rust/src/latihan/a09.rs`, lalu `cargo test a09`:

1. `harga::dengan_pajak(harga, persen)`: fungsi di dalam modul.
2. `struk::baris(nama, harga)`: memakai fungsi dari modul lain yang sudah
   di-`use` lewat `super`.
3. `versi_paket()`: versi dari `Cargo.toml` dengan `env!("CARGO_PKG_VERSION")`.

## Ringkasan

- `mod` menata kode; semuanya privat sampai diberi `pub`.
- `use` memendekkan path; `crate::`, `super::`, dan `self::` menunjuk posisi.
- Satu modul biasanya satu file; `mod nama;` menunjuk ke `nama.rs`.
- Crate dari crates.io ditambahkan dengan `cargo add`; dokumentasinya di docs.rs.
- `features` menyalakan bagian opsional; `Cargo.lock` mengunci versi.

## Cek pemahaman

1. Di dalam `mod uang`, fungsi `pisah_ribuan` tidak diberi `pub`. Bisakah `main` memanggilnya?

<details>
<summary>Jawaban</summary>

Tidak. Semua isi modul bawaannya privat; hanya kode di dalam modul `uang` (dan modul anaknya) yang bisa memanggil `pisah_ribuan`. `main` hanya bisa memanggil `uang::format_rupiah`, yang diberi `pub`.

</details>

2. Apa arti `crate::`, `super::`, dan `self::` di awal path?

<details>
<summary>Jawaban</summary>

`crate::` mulai dari akar crate (`lib.rs` atau `main.rs`), `super::` dari modul induk, dan `self::` dari modul saat ini. Contohnya `use crate::error::AppError;` dipakai dari modul mana pun di proyek kasir.

</details>

3. Di `src/lib.rs` tertulis `pub mod services;`. File mana yang dicari compiler?

<details>
<summary>Jawaban</summary>

`src/services.rs` atau `src/services/mod.rs`. Proyek kasir memakai bentuk kedua, karena modul `services` punya banyak submodul di folder yang sama.

</details>

4. Apa bedanya `Cargo.toml` dan `Cargo.lock`, dan mana yang di-commit?

<details>
<summary>Jawaban</summary>

`Cargo.toml` berisi dependency dan rentang versi yang Anda tulis. `Cargo.lock` mencatat versi persis yang dipakai, ditulis otomatis oleh cargo. Untuk aplikasi seperti proyek kasir, keduanya di-commit, agar semua orang dan server memakai versi yang sama.

</details>

5. Apa guna `features` pada `sqlx = { version = "...", features = ["postgres", ...] }`?

<details>
<summary>Jawaban</summary>

Menyalakan bagian opsional sebuah crate. sqlx mendukung banyak database; dengan feature `postgres`, hanya dukungan PostgreSQL yang dikompilasi, sehingga kompilasi lebih cepat dan program lebih kecil.

</details>
