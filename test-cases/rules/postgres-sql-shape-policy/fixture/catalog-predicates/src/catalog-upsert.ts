import { query } from '@data-stores/psql'
import { sql } from '@example/db'

export function writeAudit() {
  query(sql`INSERT INTO AUDIT.EVENTS (ID, AUDITOR_ID) VALUES ($1, $2)
    ON CONFLICT (ID) DO UPDATE SET AUDITOR_ID = EXCLUDED.AUDITOR_ID`)
}

export function writeSuppressed() {
  // no-mistakes-disable-next-line postgres-sql-shape-policy
  query(sql`INSERT INTO audit.events (id, auditor_id) VALUES ($1, $2)
    ON CONFLICT (id) DO UPDATE SET auditor_id = EXCLUDED.auditor_id`)
}
