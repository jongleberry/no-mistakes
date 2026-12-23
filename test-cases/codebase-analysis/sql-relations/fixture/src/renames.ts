import { sql } from "@example/db";

export const rename = sql`ALTER TABLE items_staging RENAME TO items`;
export const renameSchema = sql`ALTER TABLE audit.items_staging RENAME TO items`;
export const renameDynamic = (name: Name) => sql`ALTER TABLE items_staging RENAME TO ${name}`;
export const swap = sql`ALTER TABLE items SWAP WITH items_staging`;
export const alterView = sql`ALTER VIEW active AS SELECT * FROM items`;
export const policy = sql`CREATE POLICY own ON items USING (EXISTS (SELECT 1 FROM members))`;
export const rule = sql`CREATE POLICY open ON tags`;
export const matched = sql`SELECT`; export const chain = () => sql`SELECT * FROM items`.append(" WHERE 1 = 1");
export const broken = sql`SELEC`; export const next = () => sql`SELEC * FROM items`.append(" WHERE 1 = 1");
export const alterPolicy = sql`ALTER POLICY own ON items USING (EXISTS (SELECT 1 FROM members))`;
export const lines = sql`
  ALTER TABLE audit.items_staging
  RENAME TO items
`;
