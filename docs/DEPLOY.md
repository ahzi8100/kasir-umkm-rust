# Deploy Kasir UMKM ke server

Panduan ini memasang Kasir UMKM di VPS Ubuntu dengan HTTPS otomatis, lalu
menyiapkan backup harian. Tiga container berjalan di server:

| Service | Isi | Terbuka ke internet |
| --- | --- | --- |
| `caddy` | reverse proxy dan HTTPS otomatis (Let's Encrypt) | ya, port 80 dan 443 |
| `app` | aplikasi Kasir UMKM | tidak, hanya lewat Caddy |
| `db` | PostgreSQL 17 dengan volume persisten | tidak |

Semua perintah di bawah dijalankan di server, kecuali disebutkan lain.

## 1. Menyiapkan VPS

Spesifikasi minimal:

- Ubuntu 24.04 LTS.
- 1 vCPU dan 2 GB RAM. Kompilasi Rust mode release butuh memori; dengan RAM
  1 GB, tambahkan swap (lihat di bawah).
- 20 GB disk.

Login lewat SSH, perbarui sistem, dan buka port yang dibutuhkan:

```bash
sudo apt update && sudo apt upgrade -y
sudo ufw allow OpenSSH
sudo ufw allow 80/tcp
sudo ufw allow 443/tcp
sudo ufw allow 443/udp
sudo ufw enable
```

Jika RAM hanya 1 GB, buat swap 2 GB agar kompilasi tidak gagal karena kehabisan
memori:

```bash
sudo fallocate -l 2G /swapfile
sudo chmod 600 /swapfile
sudo mkswap /swapfile
sudo swapon /swapfile
echo '/swapfile none swap sw 0 0' | sudo tee -a /etc/fstab
```

## 2. Memasang Docker

Ikuti cara resmi dari repositori apt Docker
([docs.docker.com/engine/install/ubuntu](https://docs.docker.com/engine/install/ubuntu/)):

```bash
sudo apt install -y ca-certificates curl
sudo install -m 0755 -d /etc/apt/keyrings
sudo curl -fsSL https://download.docker.com/linux/ubuntu/gpg -o /etc/apt/keyrings/docker.asc
sudo chmod a+r /etc/apt/keyrings/docker.asc
echo "deb [arch=$(dpkg --print-architecture) signed-by=/etc/apt/keyrings/docker.asc] \
https://download.docker.com/linux/ubuntu $(. /etc/os-release && echo "${UBUNTU_CODENAME:-$VERSION_CODENAME}") stable" \
  | sudo tee /etc/apt/sources.list.d/docker.list > /dev/null
sudo apt update
sudo apt install -y docker-ce docker-ce-cli containerd.io docker-buildx-plugin docker-compose-plugin

# Agar bisa menjalankan docker tanpa sudo (logout lalu login lagi sesudahnya).
sudo usermod -aG docker $USER
```

Periksa: `docker compose version`.

Catatan: port yang dibuka Docker dengan `ports:` melewati aturan `ufw`. Di
`docker-compose.prod.yml` hanya Caddy yang membuka port; database dan aplikasi
sengaja tidak.

## 3. Mengarahkan domain

Di panel DNS penyedia domain, buat **A record** yang mengarah ke IP publik server:

| Tipe | Nama | Nilai |
| --- | --- | --- |
| A | `toko` (untuk `toko.contoh.id`) atau `@` (untuk domain utama) | IP server, misalnya `203.0.113.10` |

Tunggu sampai DNS tersebar, lalu periksa dari komputer mana pun:

```bash
dig +short toko.contoh.id     # harus menampilkan IP server
```

Caddy baru bisa mendapat sertifikat HTTPS jika domain sudah mengarah ke server
dan port 80 terbuka.

## 4. Mengambil kode dan mengisi `.env`

```bash
sudo mkdir -p /opt/kasir-umkm-rust
sudo chown $USER: /opt/kasir-umkm-rust
git clone https://github.com/<akun>/kasir-umkm-rust.git /opt/kasir-umkm-rust
cd /opt/kasir-umkm-rust

cp .env.prod.example .env
chmod 600 .env                # hanya pemilik file yang bisa membaca
openssl rand -hex 24          # salin hasilnya untuk POSTGRES_PASSWORD
openssl rand -base64 18       # salin hasilnya untuk PEMILIK_PASSWORD
nano .env
```

Isi yang wajib diperiksa:

| Variabel | Isi | Mengapa |
| --- | --- | --- |
| `DOMAIN` | `toko.contoh.id` | domain untuk sertifikat Caddy |
| `BASE_URL` | `https://toko.contoh.id` | harus sama persis dengan alamat di browser; jika berbeda, semua form ditolak 403 oleh cek Origin |
| `COOKIE_SECURE` | `true` | cookie sesi hanya dikirim lewat HTTPS |
| `POSTGRES_PASSWORD` | hasil `openssl rand -hex 24` | huruf dan angka saja, karena dirangkai ke URL database |
| `PEMILIK_PASSWORD` | password kuat, minimal 8 karakter | akun pemilik pertama |
| `ZONA_WAKTU` | `Asia/Jakarta`, `Asia/Makassar`, atau `Asia/Jayapura` | tanggal di laporan dan struk |

`DATABASE_URL`, `ALAMAT_SERVER`, dan `STATIC_DIR` sudah diatur oleh
`docker-compose.prod.yml`.

## 5. Menjalankan aplikasi

```bash
docker compose -f docker-compose.prod.yml up -d --build
```

Build pertama memakan waktu beberapa menit (mengompilasi Rust mode release).
Periksa hasilnya:

```bash
docker compose -f docker-compose.prod.yml ps                # ketiganya "Up", db "healthy"
docker compose -f docker-compose.prod.yml logs app | tail   # "server berjalan di ..."
curl -I https://toko.contoh.id/login                        # 200, dengan header keamanan
```

Buka `https://toko.contoh.id`, login sebagai pemilik, lalu:

1. Ganti password lewat menu akun (`/akun/password`).
2. Isi **Pengaturan** toko (nama, alamat, lebar struk).
3. Hapus baris `PEMILIK_PASSWORD` dari `.env`. Variabel itu hanya dipakai saat
   database masih kosong, jadi tidak perlu disimpan di server.

Semua container memakai `restart: unless-stopped`, jadi aplikasi otomatis
menyala lagi setelah server reboot.

## 6. Backup harian

`scripts/backup.sh` membuat file `pg_dump` terkompresi bertanggal dan menghapus
file yang berumur 14 hari atau lebih.

```bash
sudo mkdir -p /var/backups/kasir
sudo chown $USER: /var/backups/kasir
scripts/backup.sh             # coba sekali
ls -lh /var/backups/kasir
```

Jadwalkan setiap hari pukul 02.30 dengan `crontab -e`:

```cron
30 2 * * * cd /opt/kasir-umkm-rust && scripts/backup.sh >> /var/log/kasir-backup.log 2>&1
```

Buat file log-nya sekali: `sudo touch /var/log/kasir-backup.log && sudo chown $USER: /var/log/kasir-backup.log`.

Backup yang hanya ada di server ikut hilang jika server rusak. Salin folder
`/var/backups/kasir` secara berkala ke tempat lain, misalnya ke komputer toko
dengan `scp`, atau ke penyimpanan awan dengan `rclone`.

## 7. Menguji restore

Backup baru bisa dipercaya setelah restore-nya pernah dicoba. Lakukan sekali
setelah deploy, dan setiap beberapa bulan.

```bash
cd /opt/kasir-umkm-rust
F=/var/backups/kasir/kasir-YYYYMMDD-HHMMSS.sql.gz     # pilih file

# 1. Hentikan aplikasi agar tidak ada yang menulis selama restore.
docker compose -f docker-compose.prod.yml stop app

# 2. Restore. --single-transaction: jika ada error, semua dibatalkan.
gunzip -c "$F" | docker compose -f docker-compose.prod.yml exec -T db \
  psql -U kasir -d kasir -v ON_ERROR_STOP=1 --single-transaction

# 3. Nyalakan lagi.
docker compose -f docker-compose.prod.yml start app
```

File backup memakai `pg_dump --clean --if-exists`, sehingga bisa di-restore ke
database yang masih berisi (tabel lama dihapus dulu) maupun ke database kosong.

Periksa hasilnya: login, buka **Transaksi** dan **Laporan**, dan pastikan
transaksi terakhir sebelum waktu backup ada.

Jika server hilang sama sekali: siapkan server baru (langkah 1–5), lalu restore
backup terakhir dengan perintah di atas. Migrasi tidak dijalankan ulang, karena
tabel `_sqlx_migrations` ikut di-restore.

## 8. Memperbarui ke versi baru

```bash
cd /opt/kasir-umkm-rust
scripts/backup.sh                                         # selalu backup dulu
git pull
docker compose -f docker-compose.prod.yml up -d --build
docker compose -f docker-compose.prod.yml logs app | tail
```

Migrasi database baru dijalankan otomatis saat aplikasi start. Selama container
`app` diganti, aplikasi tidak bisa diakses beberapa detik.

Membersihkan image lama yang tidak terpakai: `docker image prune`.

## 9. Melihat log

```bash
docker compose -f docker-compose.prod.yml logs -f app      # aplikasi, ikuti terus
docker compose -f docker-compose.prod.yml logs caddy       # HTTPS dan sertifikat
docker compose -f docker-compose.prod.yml logs --since 1h  # semua, satu jam terakhir
```

Log memakai driver `local` yang merotasi file otomatis, jadi tidak memenuhi disk.
Untuk log lebih rinci, ubah `RUST_LOG=kasir_umkm=debug,tower_http=debug` di
`.env`, lalu `docker compose -f docker-compose.prod.yml up -d`.

Log tidak pernah memuat password, token sesi, atau hash.

## Masalah yang sering terjadi

| Gejala | Penyebab dan solusi |
| --- | --- |
| Caddy gagal mendapat sertifikat (`logs caddy` berisi error ACME) | DNS belum mengarah ke server, atau port 80/443 tertutup. Periksa `dig` dan `ufw status`. |
| Semua tombol simpan menghasilkan "Akses ditolak" (403) | `BASE_URL` tidak sama persis dengan alamat di browser (http dibanding https, atau ada `www`). |
| Login berhasil tetapi langsung kembali ke halaman login | Aplikasi dibuka lewat `http://` padahal `COOKIE_SECURE=true`. Buka lewat `https://`. |
| `app` terus restart, log: "DATABASE_URL" atau "PEMILIK_PASSWORD" | Isi `.env` belum lengkap. Database kosong membutuhkan `PEMILIK_USERNAME` dan `PEMILIK_PASSWORD`. |
| Build berhenti dengan `killed` atau `signal: 9` | Kehabisan memori saat kompilasi. Tambahkan swap (langkah 1). |
| `docker compose` menolak: "isi POSTGRES_PASSWORD di .env" | Variabel itu wajib; isi lalu jalankan ulang. |

## Mencoba konfigurasi produksi di komputer sendiri

Tanpa domain, Caddy melayani `localhost` dengan sertifikat dari CA lokalnya
sendiri (browser memberi peringatan; `curl` butuh `-k`).

```bash
cp .env.prod.example .env.prod
# Ubah: DOMAIN=localhost, BASE_URL=https://localhost, isi kedua password.
ENV_FILE=.env.prod docker compose -f docker-compose.prod.yml --env-file .env.prod up --build
```

`ENV_FILE` memilih file yang dibaca container aplikasi, dan `--env-file` memilih
file untuk mengisi `${...}` di file compose. Nama proyek `kasir-umkm-prod`
membuat container dan volume-nya terpisah dari database pengembangan.
Bersihkan setelah selesai: `docker compose -f docker-compose.prod.yml --env-file .env.prod down -v`.
