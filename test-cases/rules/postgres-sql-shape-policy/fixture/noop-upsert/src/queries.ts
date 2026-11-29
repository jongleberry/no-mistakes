import { query } from "@example/db";

export function findOrCreateEventType(name: string) {
  return query(
    `INSERT INTO event_types (name) VALUES ($1)
     ON CONFLICT (name) DO UPDATE SET name = EXCLUDED.name RETURNING id`,
    [name],
  );
}
