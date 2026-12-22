CREATE TABLE readings (
    id          BIGSERIAL PRIMARY KEY,
    value       DOUBLE PRECISION NOT NULL,
    received_at TIMESTAMPTZ NOT NULL DEFAULT now()
);
