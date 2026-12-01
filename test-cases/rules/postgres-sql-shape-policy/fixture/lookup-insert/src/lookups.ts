import { query } from '@example/db'
import sql from 'sql-template-strings'

export async function insertFirst(name: string) {
  const inserted = await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  if (inserted.rows.length > 0) return inserted
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertFirstWithTag(name: string) {
  await query(sql`INSERT INTO public.event_types (name) VALUES (${name}) ON CONFLICT (name) DO NOTHING RETURNING id`)
  return await query(sql`SELECT id FROM public.event_types WHERE name = ${name}`)
}

export async function differentKey(name: string, other: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [other])
}

export async function readFirst(name: string) {
  const found = await query('SELECT id FROM public.event_types WHERE name = $1', [name])
  if (found.rows.length > 0) return found
  return await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
}

export async function unrelatedTable(name: string) {
  await query('INSERT INTO public.accounts (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.accounts WHERE name = $1', [name])
}

export async function insertOnly(name: string) {
  return await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
}

export async function readOnly(name: string) {
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function qualifiedAlias(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT t.id AS lookup_id FROM public.event_types AS t WHERE t.name = $1', [name])
}

export async function wrongQualifier(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT other.id FROM public.event_types AS t WHERE t.name = $1', [name])
}

export async function limitOne(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1 LIMIT 1', [name])
}

export async function limitTwo(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1 LIMIT 2', [name])
}

export async function tableQualifiedKey(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE event_types.name = $1', [name])
}

export async function memberKey(name: string) {
  const holder = { name }
  await query(sql`INSERT INTO public.event_types (name) VALUES (${holder.name}) ON CONFLICT (name) DO NOTHING RETURNING id`)
  return await query(sql`SELECT id FROM public.event_types WHERE name = ${holder.name}`)
}

export async function memberRewritten(name: string, other: string) {
  const holder = { name }
  await query(sql`INSERT INTO public.event_types (name) VALUES (${holder.name}) ON CONFLICT (name) DO NOTHING RETURNING id`)
  holder.name = other
  return await query(sql`SELECT id FROM public.event_types WHERE name = ${holder.name}`)
}

export async function memberUpdated(name: string) {
  const holder = { name }
  await query(sql`INSERT INTO public.event_types (name) VALUES (${holder.name}) ON CONFLICT (name) DO NOTHING RETURNING id`)
  Object.assign(holder, { name: 'other' })
  return await query(sql`SELECT id FROM public.event_types WHERE name = ${holder.name}`)
}

export async function memberDeleted(name: string) {
  const holder = { name }
  await query(sql`INSERT INTO public.event_types (name) VALUES (${holder.name}) ON CONFLICT (name) DO NOTHING RETURNING id`)
  delete holder.name
  return await query(sql`SELECT id FROM public.event_types WHERE name = ${holder.name}`)
}

export async function memberComputed(name: string, other: string) {
  const holder = { name }
  await query(sql`INSERT INTO public.event_types (name) VALUES (${holder.name}) ON CONFLICT (name) DO NOTHING RETURNING id`)
  holder['name'] = other
  return await query(sql`SELECT id FROM public.event_types WHERE name = ${holder.name}`)
}

export async function insertWithoutConflict(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertDoUpdate(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO UPDATE SET name = EXCLUDED.name RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertTwoConflictColumns(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name, id) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertWithoutReturning(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertReturningOtherColumn(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING name', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertFromSelect(name: string) {
  await query('INSERT INTO public.event_types (name) SELECT $1 ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertManyRows(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1), ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertCastKey(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1::text) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertNullKey(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES (NULL) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertKeyNotInColumns(name: string) {
  await query('INSERT INTO public.event_types (label) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertOverriding(name: string) {
  await query('INSERT INTO public.event_types (name) OVERRIDING SYSTEM VALUE VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertThenUpdate(name: string) {
  await query('UPDATE public.event_types SET label = $1 WHERE name = $1', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function insertMultipleStatements(name: string) {
  await query('SELECT 1; SELECT 2 WHERE $1 IS NOT NULL', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function readLimitOffset(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1 LIMIT 1 OFFSET 1', [name])
}

export async function readWithCte(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('WITH t AS (SELECT 1) SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function readForUpdate(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1 FOR UPDATE', [name])
}

export async function readUnion(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1 UNION SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function readTwoTables(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types, public.accounts WHERE name = $1', [name])
}

export async function readJoin(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT event_types.id FROM public.event_types JOIN public.accounts ON true WHERE event_types.name = $1', [name])
}

export async function readWithoutWhere(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types', [name])
}

export async function readTwoColumns(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id, name FROM public.event_types WHERE name = $1', [name])
}

export async function readConstant(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT 1 FROM public.event_types WHERE name = $1', [name])
}

export async function readSubquery(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT s.id FROM (SELECT id FROM public.event_types WHERE name = $1) AS s WHERE s.id = 1', [name])
}

export async function readOtherQualifiedColumn(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT event_types.name FROM public.event_types WHERE name = $1', [name])
}

export async function readUnaliasedQualified(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT event_types.id FROM public.event_types WHERE name = $1', [name])
}

export async function readSchemaQualified(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT public.event_types.id FROM public.event_types WHERE name = $1', [name])
}

export async function readGroupBy(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1 GROUP BY id', [name])
}

export async function readHaving(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1 GROUP BY id HAVING count(*) > 0', [name])
}

export async function readOnlyRelation(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM ONLY public.event_types WHERE name = $1', [name])
}

export async function readParameterLimit(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1 LIMIT $1', [name])
}

export async function readNullKey(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = NULL', [name])
}

export async function literalKey() {
  await query('INSERT INTO public.event_types (name) VALUES (\'fixed\') ON CONFLICT (name) DO NOTHING RETURNING id')
  return await query('SELECT id FROM public.event_types WHERE name = \'fixed\'')
}

export async function reassignedKey(name: string, other: string) {
  let key = name
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [key])
  key = other
  return await query('SELECT id FROM public.event_types WHERE name = $1', [key])
}

export async function conditionalInsert(name: string, enabled: boolean) {
  if (enabled) await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function selectedRead(name: string, narrow: boolean) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query(narrow ? 'SELECT id FROM public.event_types WHERE name = $1 LIMIT 1' : 'SELECT id FROM public.event_types WHERE name = $1', [name])
}

await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', ['top'])
await query('SELECT id FROM public.event_types WHERE name = $1', ['top'])

export async function schemaQualifiedKey(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE public.event_types.name = $1', [name])
}

export async function schemaQualifiedKeyWithAlias(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT t.id FROM public.event_types AS t WHERE public.event_types.name = $1', [name])
}

export async function boundedInsertSource(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) LIMIT 0 ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function sampledRead(name: string) {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public.event_types TABLESAMPLE SYSTEM (0) WHERE name = $1', [name])
}

export async function quotedQualifiedKey(name: string) {
  await query('INSERT INTO public."Tags" (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])
  return await query('SELECT id FROM public."Tags" WHERE public."Tags".name = $1', [name])
}

export async function nestedInsertInOuterBind(name: string) {
  await query('SELECT $1::int', [await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [name])])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [name])
}

export async function nullPositionalKey() {
  await query('INSERT INTO public.event_types (name) VALUES ($1) ON CONFLICT (name) DO NOTHING RETURNING id', [null])
  return await query('SELECT id FROM public.event_types WHERE name = $1', [null])
}
