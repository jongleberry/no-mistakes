import { query } from "@example/db";

export const save = () =>
  query(
    "INSERT INTO jobs (id, a, b) VALUES (1, 2, 3) ON CONFLICT (derived) DO UPDATE SET b = EXCLUDED.b",
  );
