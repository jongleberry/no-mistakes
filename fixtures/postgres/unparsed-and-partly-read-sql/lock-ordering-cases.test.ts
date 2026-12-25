import { query } from '@example/db'

const PAGE = { tail: 'LIMIT 20', id: "'x'" }
export function usePage(tail: string, id: string) {
  PAGE.tail = tail
  PAGE.id = id
}

export async function twoStatementsQuietLockAndUnread(all: boolean) {
  await query(
    all
      ? 'SELECT 1'
      : `SELECT id FROM accounts WHERE id = 'x' FOR UPDATE; SELECT id FROM accounts WHERE id = 'x' ${PAGE.tail} FOR UPDATE`,
  )
}

export async function twoStatementsUnorderedLockAndUnread(all: boolean) {
  await query(
    all
      ? 'SELECT 1'
      : `SELECT id FROM accounts WHERE id IN ('a', 'b') FOR UPDATE; SELECT id FROM accounts WHERE id = 'x' ${PAGE.tail} FOR UPDATE`,
  )
}

export async function lockFreeForUpdateText(all: boolean) {
  await query(
    all
      ? 'SELECT 1'
      : `SELECT id FROM accounts WHERE note = 'waiting for update' AND id = ${PAGE.id}`,
  )
  await query(
    all
      ? 'SELECT 1'
      : `SELECT id FROM accounts /* waiting for update */ WHERE id = ${PAGE.id}`,
  )
}
