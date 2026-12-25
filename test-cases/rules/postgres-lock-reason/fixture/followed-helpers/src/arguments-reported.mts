// Arguments that can be SQL: each call keeps its advisory.
import { beginTransaction, one } from '@app/db'
import { packageSql } from '@app/queries'
import * as texts from './sql-text.mts'
import defaultText, { ClassSql, LATE_TEXT, LOCK_JOBS, SHARED_SQL } from './sql-text.mts'
import { RENAMED_LOCK, SUMMED } from './sql-barrel.mts'

declare function buildSql(id: string): string
declare function loadSql(id: string): Promise<string>
declare const Builder: new () => { text: string }

const cols = 'id'
const SQL = { lock: 'SELECT id FROM jobs FOR UPDATE' }
enum Statements {
  lock = 'SELECT id FROM jobs FOR UPDATE',
}

export async function direct(id: string, key: 'lock', flag: boolean) {
  await using query = await beginTransaction()
  await one(query, buildSql(id)) // call
  await one(query, await loadSql(id)) // awaited call
  await one(query, SQL.lock) // property
  await one(query, SQL[key]) // computed property
  await one(query, `SELECT ${cols}`) // template
  await one(query, `${buildSql(id)}`) // template of a call
  await one(query, [buildSql(id)]) // array
  await one(query, { text: buildSql(id) }) // object
  await one(query, new Builder().text) // new
  await one(query, sql`lock`) // tagged template
  await one(query, flag ? buildSql(id) : 'sp1') // conditional
  await one(query, Statements.lock) // enum
  await one(query, globalText) // unknown global
  await one(query, ...[buildSql(id)]) // spread
}

export async function held(id: string) {
  await using query = await beginTransaction()
  const built = buildSql(id)
  const loaded = await loadSql(id)
  const { lock } = SQL
  let assigned = ''
  assigned = buildSql(id)
  let appended = 'x'
  appended += ' FOR UPDATE'
  const parts: string[] = []
  parts.push(SQL.lock)
  await one(query, built) // held call
  await one(query, loaded) // held await
  await one(query, lock) // destructured
  await one(query, assigned) // let assigned later
  await one(query, appended) // appended
  await one(query, parts) // pushed
  await one(query, declaredLater) // declared after
  for (const each of [SQL.lock]) {
    await one(query, each) // loop value
  }
}

export async function imported() {
  await using query = await beginTransaction()
  await one(query, LOCK_JOBS) // imported
  await one(query, RENAMED_LOCK) // renamed
  await one(query, SUMMED) // sum of an imported one
  await one(query, texts.LOCK_JOBS) // namespace
  await one(query, defaultText) // default
  await one(query, SHARED_SQL.lock) // imported object
  await one(query, LATE_TEXT) // imported let
  await one(query, packageSql) // package
}

export async function defaulted(text = 'SELECT id FROM jobs') {
  await using query = await beginTransaction()
  await one(query, text) // parameter default
}

export class Repository {
  sql = SQL.lock

  async run() {
    await using query = await beginTransaction()
    await one(query, this.sql) // this
  }
}

const declaredLater = buildSql('jobs')

class JobSql {
  static readonly lock = 'SELECT id FROM jobs FOR UPDATE'
}
const Expr = class {
  static lock = 'SELECT id FROM jobs FOR UPDATE'
}
class Inherited extends JobSql {}
class Built {
  static get lock() {
    return buildSql('jobs')
  }
}
const Alias = JobSql

export async function statics() {
  await using query = await beginTransaction()
  await one(query, JobSql.lock) // local static
  await one(query, ClassSql.lock) // imported static
  await one(query, Expr.lock) // class expression
  await one(query, Inherited.lock) // inherited static
  await one(query, Built.lock) // static getter
  await one(query, Alias.lock) // alias of a class
}

export async function writtenThroughCast() {
  await using query = await beginTransaction()
  const asserted: { text?: string } = {}
  asserted!.text = SQL.lock
  const cast = {}
  ;(cast as { text: string }).text = SQL.lock
  const nested: { inner: { text?: string } } = { inner: {} }
  ;(nested.inner as { text: string })!.text = SQL.lock
  await one(query, asserted) // written through `!`
  await one(query, cast) // written through `as`
  await one(query, nested) // written below a cast member
}

type Options = { text?: string }

export async function mutatedThroughCast() {
  await using query = await beginTransaction()
  const list = {}
  ;(list as string[]).push(SQL.lock)
  const merged = {}
  Object.assign(merged as Options, { text: SQL.lock })
  await one(query, list) // pushed through `as`
  await one(query, merged) // assigned through `as`
}
