# A1 — Persiapan

**Tujuan:** memasang Rust dan editor, membuat program pertama, dan mengenal
perintah `cargo` yang dipakai setiap hari. Di akhir bab ini Anda juga bisa
membaca pesan error compiler, yang akan menjadi teman paling setia selama belajar
Rust.

## Memasang Rust

Rust dipasang lewat **rustup**, program yang mengelola versi Rust di komputer
Anda.

- **Windows**: unduh `rustup-init.exe` dari [rustup.rs](https://rustup.rs), lalu
  jalankan. Jika diminta, pasang juga "Visual Studio C++ Build Tools"; Rust
  membutuhkan linker-nya.
- **Linux dan macOS**:

  ```bash
  curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
  ```

Buka terminal baru, lalu periksa:

```bash
rustc --version    # compiler Rust
cargo --version    # pengelola proyek dan dependency
```

Memperbarui Rust kelak cukup dengan `rustup update`.

## Editor

Pakai **VS Code** dengan ekstensi **rust-analyzer**. Ekstensi ini memberi:

- garis merah di kode yang salah, sebelum Anda menjalankan apa pun,
- tipe setiap variabel yang ditampilkan samar di samping kode (*inlay hints*),
- lompat ke definisi fungsi dengan F12, termasuk ke kode crate lain.

## Program pertama dengan `cargo`

**Cargo** adalah alat serba bisa: membuat proyek, mengunduh dependency,
mengompilasi, menjalankan tes, dan banyak lagi.

```bash
cargo new halo
cd halo
cargo run
```

`cargo new` membuat dua file:

```text
halo/
├── Cargo.toml     nama proyek, versi, edition, dan daftar dependency
└── src/
    └── main.rs    kode program
```

Isi `src/main.rs` bisa diganti dengan contoh ini:

```rust
// latihan-rust/examples/a01_halo.rs
fn main() {
    let nama_toko = "Toko Berkah";
    println!("Halo, {nama_toko}!");

    // format! seperti println!, tetapi hasilnya String, bukan dicetak.
    let salam = format!("Selamat datang di {nama_toko}");
    println!("{salam} ({} huruf)", salam.len());
}
```

- `fn main()` adalah titik awal setiap program.
- `println!` dan `format!` diakhiri tanda seru karena keduanya **makro**, kode
  yang menghasilkan kode. Untuk sekarang anggap saja fungsi istimewa.
- `{nama_toko}` di dalam teks diganti dengan isi variabel itu. `{}` diisi
  argumen berikutnya.

## Perintah `cargo` sehari-hari

| Perintah | Fungsi |
| --- | --- |
| `cargo run` | kompilasi lalu jalankan |
| `cargo check` | periksa kode tanpa membuat program; jauh lebih cepat dari `build` |
| `cargo build` | kompilasi (mode debug) ke `target/debug/` |
| `cargo build --release` | kompilasi teroptimasi ke `target/release/` |
| `cargo test` | jalankan semua tes |
| `cargo fmt` | rapikan format kode sesuai gaya standar Rust |
| `cargo clippy` | periksa kode dengan ratusan aturan tambahan (*lint*) |

Di proyek kasir, tiga pemeriksaan wajib sebelum commit adalah `cargo fmt --all
-- --check`, `cargo clippy --all-targets -- -D warnings`, dan `cargo test`.
`-D warnings` membuat setiap peringatan dianggap error.

## Membaca pesan error compiler

Compiler Rust terkenal cerewet, tetapi pesannya sangat membantu. Misalnya kode
ini mengubah variabel yang tidak boleh diubah:

```rust
let harga = 3_500;
harga = 4_000;
```

Pesannya berbentuk seperti ini:

```text
error[E0384]: cannot assign twice to immutable variable `harga`
 --> src/main.rs:3:5
  |
2 |     let harga = 3_500;
  |         ----- first assignment to `harga`
3 |     harga = 4_000;
  |     ^^^^^^^^^^^^^ cannot assign twice to immutable variable
  |
help: consider making this binding mutable
  |
2 |     let mut harga = 3_500;
  |         +++
```

Cara membacanya:

1. **Baris pertama**: jenis error dan kodenya (`E0384`).
2. **`-->`**: file, baris, dan kolom.
3. **Potongan kode** dengan penanda `^^^` di tempat yang salah dan `---` di
   tempat terkait.
4. **`help:`**: saran perbaikan, sering kali tinggal disalin.

Penjelasan panjang untuk setiap kode error tersedia lewat
`rustc --explain E0384`.

Kebiasaan yang membantu: perbaiki **error pertama** dulu, lalu jalankan lagi.
Error berikutnya sering hanya akibat dari error pertama.

## Di proyek kasir

- `Cargo.toml`: nama paket `kasir-umkm`, edition 2024, dan semua dependency.
- `src/main.rs`: `main` yang async (bab [A11](A11-async-dan-konkurensi.md)),
  membaca konfigurasi lalu menyalakan server.
- `README.md` dan `CLAUDE.md`: perintah yang dipakai sehari-hari.

## Latihan

Proyek latihan ada di folder `latihan-rust/`, terpisah dari aplikasi kasir.

```bash
cd latihan-rust
cargo test a01        # gagal: fungsinya masih berisi todo!()
```

Buka `latihan-rust/src/latihan/a01.rs`, lalu kerjakan:

1. `salam(nama)`: kembalikan `"Halo, <nama>!"` dengan `format!`.
2. `luas(panjang, lebar)`: kembalikan hasil kali keduanya.

Jalankan `cargo test a01` lagi sampai lulus. Jawabannya ada di
`src/solusi/a01.rs`; `cargo test --features solusi` menjalankan tes terhadap
jawaban itu.

Contoh di bab ini bisa dijalankan dengan `cargo run --example a01_halo`.

## Ringkasan

- Pasang Rust lewat rustup; perbarui dengan `rustup update`.
- VS Code dengan rust-analyzer menunjukkan error sebelum kode dijalankan.
- `cargo new`, `run`, `check`, `test`, `fmt`, dan `clippy` adalah perintah harian.
- Pesan error compiler berisi lokasi, penjelasan, dan sering kali saran
  perbaikan. Perbaiki error pertama lebih dulu.

## Cek pemahaman

1. Apa bedanya `cargo check`, `cargo build`, dan `cargo run`? Mana yang paling cepat untuk sekadar memeriksa apakah kode sudah benar?

<details>
<summary>Jawaban</summary>

`cargo check` hanya memeriksa kode tanpa membuat program, jadi paling cepat. `cargo build` mengompilasi menjadi program di `target/debug/`. `cargo run` mengompilasi lalu menjalankannya.

</details>

2. Compiler menampilkan 12 error sekaligus. Mana yang sebaiknya diperbaiki lebih dulu?

<details>
<summary>Jawaban</summary>

Error pertama. Error-error berikutnya sering hanya akibat dari error pertama, dan ikut hilang setelah error pertama diperbaiki. Jalankan lagi setelah setiap perbaikan.

</details>

3. Apa arti `-D warnings` pada `cargo clippy --all-targets -- -D warnings`?

<details>
<summary>Jawaban</summary>

Setiap peringatan (*warning*) dianggap error, sehingga perintahnya gagal. Di proyek kasir, kode tidak boleh di-commit selama masih ada peringatan.

</details>

4. Di pesan error, apa arti baris yang diawali `help:`, dan bagaimana mendapat penjelasan panjang untuk kode seperti `E0384`?

<details>
<summary>Jawaban</summary>

`help:` adalah saran perbaikan dari compiler; tanda `+` menunjukkan teks yang disarankan untuk ditambahkan. Penjelasan panjang didapat dengan `rustc --explain E0384`.

</details>
