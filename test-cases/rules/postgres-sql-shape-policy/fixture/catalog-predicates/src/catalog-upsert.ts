import { query } from '@data-stores/psql'
import { sql } from '@example/db'

export function writeAudit() {
  query(sql`INSERT INTO AUDIT.EVENTS (ID, AUDITOR_ID) VALUES ($1, $2)
    ON CONFLICT (ID) DO UPDATE SET AUDITOR_ID = EXCLUDED.AUDITOR_ID`)
}
