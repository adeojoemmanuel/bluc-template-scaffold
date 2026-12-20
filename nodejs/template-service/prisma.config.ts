import 'dotenv/config';
import { defineConfig } from 'prisma/config';

// Used by the Prisma CLI (generate, migrate). The running service builds its
// own connection in src/kit/db/prisma.service.ts.
const url = process.env.DATABASE_URL ?? '';
const schema = process.env.DATABASE_SCHEMA ?? 'template_service';

export default defineConfig({
  schema: 'prisma/schema.prisma',
  migrations: { path: 'prisma/migrations' },
  datasource: {
    // Prisma Migrate reads the target Postgres schema from ?schema=.
    url: url && !url.includes('schema=') ? `${url}${url.includes('?') ? '&' : '?'}schema=${schema}` : url,
  },
});
