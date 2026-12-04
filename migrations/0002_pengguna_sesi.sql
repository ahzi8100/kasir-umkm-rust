-- Akun pengguna (pemilik dan kasir) dan sesi login yang aktif.
CREATE TABLE pengguna (
    id            BIGSERIAL PRIMARY KEY,
    username      TEXT NOT NULL UNIQUE,   -- huruf kecil, 3–32 karakter [a-z0-9_.]
    nama          TEXT NOT NULL,
    password_hash TEXT NOT NULL,          -- string PHC argon2
    peran         TEXT NOT NULL CHECK (peran IN ('pemilik', 'kasir')),
    aktif         BOOLEAN NOT NULL DEFAULT TRUE,
    dibuat_pada   TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE sesi (
    token_hash       TEXT PRIMARY KEY,    -- hex SHA-256 dari token di cookie
    pengguna_id      BIGINT NOT NULL REFERENCES pengguna (id) ON DELETE CASCADE,
    kedaluwarsa_pada TIMESTAMPTZ NOT NULL,
    dibuat_pada      TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX idx_sesi_pengguna ON sesi (pengguna_id);
