// Arguments whose shape proves they are no SQL: no advisory.
import { beginTransaction, one } from '@app/db'
import * as values from './sql-text.mts'
import { ClassSql, JOB_EVENT, JOB_LIMIT, JobStatus } from './sql-text.mts'

declare function next(): string

const EVENTS = { started: 'job.started' }
const PAGE = 50
let attempts = 0

export async function quiet(
  id: string,
  input: { name: string },
  { label }: { label: string },
  items: string[],
  flag: boolean,
) {
  await using query = await beginTransaction()
  await using other = await beginTransaction()
  const options = { query, limit: 5 }
  attempts += 1
  await one(query) // executor
  await one(query, other) // two executors
  await one({ query }) // options
  await one(options) // held options
  await one({ ...options, retries: 2 }) // spread options
  await one(query, 5) // number
  await one(query, true) // boolean
  await one(query, null) // null
  await one(query, undefined) // undefined
  await one(query, 'sp1') // word
  await one(query, `sp_${id}`) // prefixed template
  await one(query, 'sp_' + next()) // prefixed sum
  await one(query, id) // parameter
  await one(query, input.name) // parameter property
  await one(query, label) // destructured parameter
  await one(query, () => 'SELECT id FROM jobs') // callback
  await one(query, next) // function name
  await one(query, EVENTS.started) // object member
  await one(query, JOB_EVENT) // imported word
  await one(query, values.JOB_EVENT) // namespace word
  await one(query, JOB_LIMIT) // imported number
  await one(query, JobStatus.open) // imported enum
  await one(query, PAGE) // numeric const
  await one(query, attempts) // numeric let
  await one(query, items.length > 1) // comparison
  await one(query, !flag) // negation
  await one(query, JOB_LIMIT + 1) // imported arithmetic
  for (const item of items) {
    await one(query, item) // loop over a parameter
  }
  try {
    await one(query, [id, PAGE]) // array of values
  } catch (error) {
    await one(query, error) // catch parameter
  }
}

class JobRow {
  static kind = 'job'
  id = 'SELECT id FROM jobs'
}

export async function classes() {
  await using query = await beginTransaction()
  await one(query, JobRow) // class passed itself
  await one(query, JobRow.kind) // static word
  await one(query, ClassSql) // imported class passed itself
}

type Options = { text?: string }

export async function writtenThroughCast() {
  await using query = await beginTransaction()
  const asserted: { text?: number } = {}
  asserted!.text = PAGE
  const cast = {}
  ;(cast as Options).text = JOB_EVENT
  const list = {}
  ;(list as string[]).push('sp1')
  const merged = {}
  Object.assign(merged as Options, { text: JOB_EVENT })
  await one(query, asserted) // written through `!`
  await one(query, cast) // written through `as`
  await one(query, list) // pushed through `as`
  await one(query, merged) // assigned through `as`
}
