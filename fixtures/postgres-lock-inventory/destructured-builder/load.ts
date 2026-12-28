import { read } from 'db'
import sql from 'sql-template-strings'
import { imported } from './helper'

function direct(n) {
  const query = sql`/* listItems */ SELECT id FROM items`
  query.append(sql` LIMIT ${n}`)
  return query
}
function selectIds(n) {
  const query = sql`/* listItems */ SELECT id FROM items`
  query.append(sql` LIMIT ${n}`)
  return { query }
}
function nested() {
  const query = sql`/* nested */ SELECT id FROM items`
  return { data: { query } }
}
async function later() {
  const query = sql`/* later */ SELECT id FROM items`
  return { query }
}
function pair() {
  const query = sql`/* lock */ SELECT id FROM items FOR UPDATE`
  const other = sql`/* second */ SELECT id FROM posts`
  return { query, other }
}
function getter() {
  const query = sql`SELECT 1`
  return { get query() { return choose(query) } }
}
function computed(key) {
  const query = sql`SELECT 2`
  return { [key]: query }
}
function spread(input) {
  const query = sql`SELECT 3`
  return { query, ...input }
}

export function controlRead(n, input) {
  const control = direct(n)
  return read(control)
}
export function list(n, input) {
  const { query } = selectIds(n)
  return read(query)
}
export function renamed(n, input) {
  const { query: q } = selectIds(n)
  return read(q)
}
export function defaulted(n, input) {
  const { query: d = input } = selectIds(n)
  return read(d)
}
export function deep(n, input) {
  const { data: { query: nestedQuery } } = nested()
  return read(nestedQuery)
}
export function member(n, input) {
  return read(selectIds(n).query)
}
export function external(n, input) {
  const { query: remote } = imported(n)
  return read(remote)
}
export async function delayedRead(n, input) {
  const { query: delayed } = await later()
  return read(delayed)
}
export function both(n, input) {
  const { query: locked, other } = pair()
  read(locked)
  return read(other)
}
export function accessor(n, input) {
  const { query: dynamic } = getter()
  return read(dynamic)
}
export function keyedRead(n, input) {
  const { query: keyed } = computed(input)
  return read(keyed)
}
export function overwrittenRead(n, input) {
  const { query: overwritten } = spread(input)
  return read(overwritten)
}
export function changedRead(n, input) {
  const result = selectIds(n)
  result.query = input
  const { query: changed } = result
  return read(changed)
}
export function unknown(n, input) {
  return read(input)
}
