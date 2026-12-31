CREATE TABLE organizations (
    id          BIGSERIAL PRIMARY KEY,
    parent_id   BIGINT REFERENCES organizations (id),
    name        TEXT NOT NULL,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT not_self_parent CHECK (parent_id <> id),
    CONSTRAINT unique_name_per_parent UNIQUE (parent_id, name)
);
-- exactly one root: a unique index over a constant value, restricted to rows without a parent
CREATE UNIQUE INDEX one_root_organization ON organizations ((parent_id IS NULL)) WHERE parent_id IS NULL;

CREATE TABLE sites (
    id               BIGSERIAL PRIMARY KEY,
    organization_id  BIGINT NOT NULL REFERENCES organizations (id),
    name             TEXT NOT NULL,
    created_at       TIMESTAMPTZ NOT NULL DEFAULT now(),
    CONSTRAINT unique_site_name_per_organization UNIQUE (organization_id, name)
);

-- the OAuth-client equivalent of forestfloor's Assignment
CREATE TABLE client_organizations (
    client_id        TEXT NOT NULL,
    organization_id  BIGINT NOT NULL REFERENCES organizations (id),
    PRIMARY KEY (client_id, organization_id)
);

-- Backfill: existing sensors need a site before site_id can be NOT NULL.
-- Only creates the placeholder rows if there are sensors (fresh/test databases stay empty).
INSERT INTO organizations (name) SELECT 'root' WHERE EXISTS (SELECT 1 FROM sensors);
INSERT INTO sites (organization_id, name) SELECT id, 'unassigned' FROM organizations WHERE parent_id IS NULL;

ALTER TABLE sensors ADD COLUMN site_id BIGINT REFERENCES sites (id);
UPDATE sensors SET site_id = (SELECT id FROM sites WHERE name = 'unassigned');
ALTER TABLE sensors ALTER COLUMN site_id SET NOT NULL;
CREATE INDEX idx_sensors_site_id ON sensors (site_id);
