-- Runs inside this service's own schema (DATABASE_SCHEMA, default template_service):
-- src/kit sets search_path on every connection, so table names stay unqualified.
-- Migrations are append-only: never edit one that has shipped; add a new file.

CREATE TABLE items (
    id          UUID        PRIMARY KEY,
    name        TEXT        NOT NULL UNIQUE,
    description TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX items_created_at_idx ON items (created_at DESC);
