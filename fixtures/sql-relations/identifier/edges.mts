import sql from 'sql-template-strings'
import {pick as allowed, other} from './helpers.mts'
import {pick as foreign} from './other.mts'
export function reads(config, flag) {
  const table = allowed(config.wrong, config.source)
  const alias = table
  sql`SELECT * FROM `.append(alias)
  sql`UPDATE `.append(allowed(null, config.target)).append(sql` SET n = 1`)
  sql`SELECT * FROM inventory WHERE n = `.append(allowed(null, config.value))
  sql`SELECT * FROM `.append(other(null, config.other))
  sql`SELECT * FROM `.append(foreign(null, config.foreign))
  sql`SELECT * FROM `.append(allowed?.(null, config.optional))
  sql`SELECT * FROM `.append(allowed(null, config?.optional))
  sql`SELECT * FROM `.append(allowed(null, flag ? config.a : config.b))
  sql`SELECT * FROM `.append(allowed(...args, config.unknown))
  let changed = allowed(null, config.changed)
  changed = flag ? changed : 'other'
  sql`SELECT * FROM `.append(changed)
  const q = sql`UPDATE `
  if (flag) q.append(table)
  const r = sql`UPDATE `
  r?.append(table)
  sql`SELECT * FROM `.append(allowed(null, config.schema)).append('.items')
}
function shadow(config, allowed) {
  sql`DELETE FROM `.append(allowed(null, config.shadow))
}
function pick(x, y) { return y }
sql`DELETE FROM `.append(pick(null, config.local))
function builders(config) {
  const query = sql`SELECT * FROM `
  addItems(query)
  const alias = query
  alias.append(allowed(null, config.falsePositive))
  const direct = sql`SELECT * FROM `
  direct.append(allowed(null, config.direct))
}
function addItems(query) { query.append('items WHERE id = ') }
