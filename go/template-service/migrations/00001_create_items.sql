-- Runs inside this service's own schema (DATABASE_SCHEMA, default template_service):
-- every connection's search_path points at it, so table names stay unqualified.
-- Migrations are append-only: never edit one that has shipped; add a new file
-- with the next number (`make migration name=add_something`).

-- +goose Up
CREATE TABLE items (
    id          UUID        PRIMARY KEY,
    name        TEXT        NOT NULL UNIQUE,
    description TEXT,
    created_at  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX items_created_at_idx ON items (created_at DESC);

-- +goose Down
DROP TABLE items;
