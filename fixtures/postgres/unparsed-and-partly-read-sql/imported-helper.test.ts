import { query } from '@example/db'
import { condition } from './helpers'

const PAGE = { tail: 'LIMIT 20' }
export function usePage(tail: string) {
  PAGE.tail = tail
}

export async function list() {
  await query(`SELECT id FROM accounts WHERE ${condition()} ${PAGE.tail}`)
}
