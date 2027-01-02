import sql from 'sql-template-strings'
import { query } from './db'

export function view(flags: boolean[]) {
  const rows = sql`SELECT to_jsonb(l)`
  if (flags[0]) rows.append(sql`, 1`)
  if (flags[1]) rows.append(sql`, 2`)
  if (flags[2]) rows.append(sql`, 3`)
  if (flags[3]) rows.append(sql`, l.active`)
  if (flags[4]) rows.append(sql` FROM ledger_view l WHERE l.id = 1`)
  else rows.append(sql` FROM ledger l WHERE l.id = 1`)
  return query(rows)
}

export function collision(flags: boolean[]) {
  const rows = sql`SELECT l.id FROM ledger l`
  if (flags[0]) rows.append(sql` JOIN a ON a.id = l.id`)
  if (flags[1]) rows.append(sql` JOIN b ON b.id = l.id`)
  if (flags[2]) rows.append(sql` JOIN c ON c.id = l.id`)
  if (flags[3]) rows.append(sql` JOIN d ON d.id = l.id`)
  if (flags[4]) rows.append(sql` JOIN books x ON x.id = l.id`)
  if (flags[5]) rows.append(sql` JOIN books y ON y.id = l.id`)
  return query(rows)
}

export function opaque(text: string) {
  return query(text)
}
