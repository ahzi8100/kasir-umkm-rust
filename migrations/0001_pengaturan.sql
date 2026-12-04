-- Identitas toko dan pengaturan struk. Tabel ini selalu berisi tepat satu baris (id = 1).
CREATE TABLE pengaturan_toko (
    id              SMALLINT PRIMARY KEY DEFAULT 1 CHECK (id = 1),
    nama_toko       TEXT NOT NULL DEFAULT 'Toko Saya',
    alamat          TEXT NOT NULL DEFAULT '',
    telepon         TEXT NOT NULL DEFAULT '',
    catatan_struk   TEXT NOT NULL DEFAULT 'Terima kasih atas kunjungan Anda',
    lebar_struk_mm  SMALLINT NOT NULL DEFAULT 58 CHECK (lebar_struk_mm IN (58, 80)),
    diperbarui_pada TIMESTAMPTZ NOT NULL DEFAULT now()
);

INSERT INTO pengaturan_toko (id) VALUES (1);
