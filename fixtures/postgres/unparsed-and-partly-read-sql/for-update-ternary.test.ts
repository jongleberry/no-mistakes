import { query } from '@example/db'

const PAGE = { tail: 'LIMIT 20' }
export function usePage(tail: string) {
  PAGE.tail = tail
}

export async function lockTernary(all: boolean) {
  await query(all ? 'SELECT 1' : `SELECT id FROM accounts WHERE id = 'x' ${PAGE.tail} FOR UPDATE`)
}
