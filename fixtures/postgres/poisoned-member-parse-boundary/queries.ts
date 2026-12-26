import { query } from '@example/db'
import { customSql } from '@example/sql'

const PAGE_OPTS = { tail: 'LIMIT 10' }
export function setPageOpts(tail: string) {
  PAGE_OPTS.tail = tail
}

export async function parseBoundary(all: boolean, ledgerId: string) {
  // 1: Dirty — bound value in statement 1 must not hide statement 2's parse error before poisoned tail in statement 3.
  await query(customSql`SELECT id FROM ledgers WHERE id = ${ledgerId}; SELECT id FROM ledgers WHERE; SELECT id FROM ledgers ` + PAGE_OPTS.tail)
  // 2: Clean twin — valid statement 2 reports only not statically recoverable.
  await query(customSql`SELECT id FROM ledgers WHERE id = ${ledgerId}; SELECT id FROM ledgers WHERE id = ${ledgerId}; SELECT id FROM ledgers ` + PAGE_OPTS.tail)
  // 3: Dirty variant — ternary branch keeps statement 2's parse error before poisoned tail in statement 3.
  await query(all ? 'SELECT id FROM ledgers WHERE id = $1' : customSql`SELECT id FROM ledgers WHERE id = ${ledgerId}; SELECT id FROM ledgers WHERE; SELECT id FROM ledgers ` + PAGE_OPTS.tail)
  // 4: Clean twin variant — valid statement 2 in ternary branch reports only not statically recoverable.
  await query(all ? 'SELECT id FROM ledgers WHERE id = $1' : customSql`SELECT id FROM ledgers WHERE id = ${ledgerId}; SELECT id FROM ledgers WHERE id = ${ledgerId}; SELECT id FROM ledgers ` + PAGE_OPTS.tail)
}
