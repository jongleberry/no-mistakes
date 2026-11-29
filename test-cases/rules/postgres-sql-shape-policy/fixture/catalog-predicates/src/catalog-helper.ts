import { sql } from '@example/db'

export function labelSelect() {
  return sql`SELECT network FROM labels
    WHERE network IS NULL OR network = $1`
}
