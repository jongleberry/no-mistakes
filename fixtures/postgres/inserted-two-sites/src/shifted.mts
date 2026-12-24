import type { TxQuery } from '@db/client'

// The optional part in front of the constant has more lines in one arm.
const ROWS = `
SELECT id FROM r OFFSET 1 FOR UPDATE;
SELECT id FROM r OFFSET 1 FOR UPDATE`

export function lockRows(query: TxQuery, warm: boolean) {
  return query(`${warm ? 'SELECT 0;\n\n' : ''}SELECT 1; ${ROWS}`)
}
