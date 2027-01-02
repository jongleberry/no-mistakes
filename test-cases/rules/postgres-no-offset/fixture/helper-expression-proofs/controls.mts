import { query } from '@example/db'
import sql from 'sql-template-strings'
import { missing } from './absent.mjs'
import { columns } from './fields.mjs'

function format(name: string) {
  return `t.${name}`
}

function shadow(format: (name: string) => string) {
  return ['id'].map(name => format(name)).join(', ')
}

function alias() {
  const other = format
  return ['id'].map(name => other(name)).join(', ')
}

function mutable() {
  let current = format
  current = missing
  return ['id'].map(name => current(name)).join(', ')
}

function optional() {
  return ['id'].map(name => format?.(name)).join(', ')
}

function absent() {
  return ['id'].map(name => missing(name)).join(', ')
}

function supplied(name: string) {
  if (!/^[a-z]+$/.test(name)) throw new Error()
  return name
}

export function controls(name: string, flag: boolean) {
  query(sql`SELECT `.append(shadow(missing)))
  query(sql`SELECT `.append(alias()))
  query(sql`SELECT `.append(mutable()))
  query(sql`SELECT `.append(optional()))
  query(sql`SELECT `.append(absent()))
  query(sql`SELECT `.append(supplied(name)))
  query(sql`SELECT `.append(flag ? columns() : name))
}
