import sql from 'sql-template-strings'

declare const enabled: boolean
const statement = sql``
statement.append(enabled
  ? sql`SELECT id FROM events WHERE user_id = $1 OR item_id = $1`
  : sql`SELECT amount FROM labels WHERE amount IS NULL OR amount = $1`)
