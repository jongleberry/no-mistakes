import { query } from "@example/db";

export const save = () =>
  query(
    "INSERT INTO jobs (id, a) VALUES (1, 2) ON CONFLICT ON CONSTRAINT jobs_derived_key DO UPDATE SET a = EXCLUDED.a",
  );
