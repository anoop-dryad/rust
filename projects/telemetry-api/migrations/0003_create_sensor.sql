CREATE TABLE sensors (
    id          BIGSERIAL PRIMARY KEY,
    eui         BYTEA NOT NULL UNIQUE CHECK (octet_length(eui) = 8),
    serial_id   VARCHAR(100) NOT NULL UNIQUE,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

-- Dev data only: existing readings point at sensors that don't exist yet.
DELETE FROM readings;

ALTER TABLE readings
    ALTER COLUMN sensor_id TYPE BIGINT,
    ALTER COLUMN sensor_id SET NOT NULL,
    ADD CONSTRAINT fk_readings_sensor
        FOREIGN KEY (sensor_id) REFERENCES sensors (id);

CREATE INDEX idx_readings_sensor_id ON readings (sensor_id);
