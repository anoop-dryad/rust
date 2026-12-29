CREATE TABLE clients (
    client_id          TEXT PRIMARY KEY,
    secret_hash        TEXT NOT NULL,
    allowed_scopes     TEXT[] NOT NULL DEFAULT '{}',
    allowed_audiences  TEXT[] NOT NULL DEFAULT '{}',
    disabled           BOOLEAN NOT NULL DEFAULT false,
    created_at         TIMESTAMPTZ NOT NULL DEFAULT now()
);
