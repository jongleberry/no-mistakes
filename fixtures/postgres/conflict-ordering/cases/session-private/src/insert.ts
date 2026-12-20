import { query } from "@example/db";

export const stage = () => query(`
  INSERT INTO pg_temp.candidates (id) SELECT id FROM source WHERE id = $1
  ON CONFLICT (id) DO NOTHING
`);

export const folded = () => query(`
  INSERT INTO PG_TEMP.items (id) SELECT id FROM source ON CONFLICT DO NOTHING
`);

export const quoted = () => query(`
  INSERT INTO "pg_temp".items (id) SELECT id FROM source ON CONFLICT (id) DO NOTHING
`);

export const shared = () => query(`
  INSERT INTO items (id) SELECT id FROM source ON CONFLICT (id) DO NOTHING
`);

export const other = () => query(`
  INSERT INTO "PG_TEMP".items (id) SELECT id FROM source ON CONFLICT DO NOTHING
`);

export const dotted = () => query(`
  INSERT INTO "pg_temp.items" (id) SELECT id FROM source ON CONFLICT DO NOTHING
`);
