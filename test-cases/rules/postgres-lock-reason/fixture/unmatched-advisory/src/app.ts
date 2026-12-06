import { query } from "@example/db";

export async function run() {
  return query("DO $$ BEGIN PERFORM pg_catalog.pg_advisory_xact_lock(42); END $$;");
}
