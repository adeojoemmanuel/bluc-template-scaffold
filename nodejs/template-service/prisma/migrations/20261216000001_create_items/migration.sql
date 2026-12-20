-- Runs inside this service's own schema (DATABASE_SCHEMA, default template_service).
-- Migrations are append-only: never edit one that has shipped; add a new one with
-- `npm run migrate:new -- <name>`.

-- CreateTable
CREATE TABLE "items" (
    "id" UUID NOT NULL,
    "name" TEXT NOT NULL,
    "description" TEXT,
    "created_at" TIMESTAMPTZ(6) NOT NULL DEFAULT CURRENT_TIMESTAMP,

    CONSTRAINT "items_pkey" PRIMARY KEY ("id")
);

-- CreateIndex
CREATE UNIQUE INDEX "items_name_key" ON "items"("name");

-- CreateIndex
CREATE INDEX "items_created_at_idx" ON "items"("created_at" DESC);
