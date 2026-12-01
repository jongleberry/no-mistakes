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
