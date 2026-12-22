import { query } from "./db";

export async function runProceduralBatch(): Promise<void> {
  // query: runProceduralBatch
  await query(`
    DO $$
    BEGIN
      EXECUTE 'INSERT INTO quiet_items (id, label) VALUES (''018f1234-5678-7000-8000-000000000001'', ''alpha'') ON CONFLICT (id) DO UPDATE SET id = EXCLUDED.id';
      EXECUTE 'INSERT INTO quiet_items (id, label) VALUES (';
    END
    $$;
  `);
}
