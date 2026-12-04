#!/usr/bin/env bash
# Backup database Kasir UMKM: pg_dump terkompresi bertanggal, simpan 14 hari.
#
# Pemakaian (dari folder proyek di server):
#   scripts/backup.sh
#
# Pengaturan lewat environment (opsional):
#   DIR_BACKUP     folder tujuan            (bawaan: /var/backups/kasir)
#   SIMPAN_HARI    lama file disimpan        (bawaan: 14)
#   COMPOSE_FILE   file compose produksi     (bawaan: docker-compose.prod.yml)
#
# Contoh jadwal cron harian pukul 02.30 (crontab -e):
#   30 2 * * * cd /opt/kasir-umkm-rust && scripts/backup.sh >> /var/log/kasir-backup.log 2>&1
#
# Restore (hentikan aplikasi dulu agar tidak ada yang menulis):
#   docker compose -f docker-compose.prod.yml stop app
#   gunzip -c /var/backups/kasir/kasir-YYYYMMDD-HHMMSS.sql.gz \
#     | docker compose -f docker-compose.prod.yml exec -T db \
#       psql -U kasir -d kasir -v ON_ERROR_STOP=1 --single-transaction
#   docker compose -f docker-compose.prod.yml start app

set -euo pipefail

DIR_BACKUP=${DIR_BACKUP:-/var/backups/kasir}
SIMPAN_HARI=${SIMPAN_HARI:-14}
COMPOSE_FILE=${COMPOSE_FILE:-docker-compose.prod.yml}

# Jalankan dari folder proyek, di mana pun skrip ini dipanggil.
cd "$(dirname "$0")/.."

mkdir -p "$DIR_BACKUP"
file="$DIR_BACKUP/kasir-$(date +%Y%m%d-%H%M%S).sql.gz"

# Tulis ke file sementara dulu. Jika pg_dump gagal di tengah jalan, file
# setengah jadi dihapus dan tidak pernah terlihat seperti backup yang sah.
trap 'rm -f "$file.tmp"' EXIT

# --clean --if-exists: file backup menghapus tabel lama sebelum membuatnya
# lagi, sehingga bisa langsung di-restore ke database yang sudah berisi.
docker compose -f "$COMPOSE_FILE" exec -T db \
  pg_dump -U kasir -d kasir --clean --if-exists --no-owner \
  | gzip > "$file.tmp"
mv "$file.tmp" "$file"

# Hapus backup yang berumur SIMPAN_HARI hari atau lebih.
find "$DIR_BACKUP" -name 'kasir-*.sql.gz' -type f -mtime "+$((SIMPAN_HARI - 1))" -delete

echo "$(date '+%Y-%m-%d %H:%M:%S') backup selesai: $file ($(du -h "$file" | cut -f1))"
