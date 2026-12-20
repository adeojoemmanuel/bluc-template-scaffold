#!/bin/sh
# Applies pending Prisma migrations, then starts the service.
# Set DATABASE_RUN_MIGRATIONS=false when a separate job runs them
# (recommended with many replicas; `prisma migrate deploy` takes a lock, so
# concurrent runs are safe but slow down startup).
set -e

if [ "${DATABASE_RUN_MIGRATIONS:-true}" != "false" ]; then
  ./node_modules/.bin/prisma migrate deploy
fi

exec node dist/main.js
