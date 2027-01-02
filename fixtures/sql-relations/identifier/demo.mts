import sql from 'sql-template-strings'
import {write} from 'db'
import {assertWhitelistedSqlIdentifier} from './helpers.mts'
export function first(config) {
 const table = assertWhitelistedSqlIdentifier(config.entityTable, entityTables, 'entityTable')
 const query = sql`UPDATE `
 query.append(table).append(sql` SET value = 1`)
 return write(query)
}
export function second(config) {
 return write(sql`UPDATE `.append(config.entityTable).append(sql` SET value = 1`))
}
