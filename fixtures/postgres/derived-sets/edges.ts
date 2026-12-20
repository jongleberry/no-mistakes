import { query } from '@example/db'

const ROOT = [
  { table: 'a_votes', live: true, kind: 'x' },
  { table: 'b_votes', live: false, kind: 'y' },
] as const
const EFFECTFUL = [{ table: 'a_votes', live: true, kind: 'x' }] as const
const SECOND = [{ table: 'a_votes' }] as const
let LATER = [{ table: 'a_votes' }]
const MUTATED = [{ table: 'a_votes' }]
MUTATED.push({ table: 'b_votes' })

// Each set is built from ROOT. The expansions are bounded, so only the sets that cannot be closed report.

const FILTER_EQ = [...ROOT.filter(c => c.kind === 'x').map(c => ({ table: c.table }))]
for (const row of FILTER_EQ) await query(`SELECT 1 FROM ${row.table}`)
const FILTER_NE = [...ROOT.filter(c => c.kind !== 'x').map(c => ({ table: c.table }))]
for (const row of FILTER_NE) await query(`SELECT 1 FROM ${row.table}`)
const FILTER_NOT = [...ROOT.filter(c => !c.live)]
for (const row of FILTER_NOT) await query(`SELECT 1 FROM ${row.table}`)
const FILTER_AND = [...ROOT.filter(c => c.live && c.kind === 'x')]
for (const row of FILTER_AND) await query(`SELECT 1 FROM ${row.table}`)
const FILTER_OR = [...ROOT.filter(c => c.live || c.kind === 'y')]
for (const row of FILTER_OR) await query(`SELECT 1 FROM ${row.table}`)
const FLAT_PLAIN = [...ROOT.flatMap(c => ({ table: c.table }))]
for (const row of FLAT_PLAIN) await query(`SELECT 1 FROM ${row.table}`)
const FLAT_PAIR = [...ROOT.flatMap(c => [{ table: c.table }, { table: c.table }])]
for (const row of FLAT_PAIR) await query(`SELECT 1 FROM ${row.table}`)
const BARE = [...ROOT.map(c => c)]
for (const row of BARE) await query(`SELECT 1 FROM ${row.table}`)
const CHAINED = [...ROOT.filter(c => c.live).map(c => ({ table: c.table }))]
for (const row of CHAINED) await query(`SELECT 1 FROM ${row.table}`)
const SLICED = [...EFFECTFUL.slice(0)]
for (const row of SLICED) await query(`SELECT 1 FROM ${row.table}`)
const FUNCTION_EXPR = [...EFFECTFUL.map(function (c) { return c })]
for (const row of FUNCTION_EXPR) await query(`SELECT 1 FROM ${row.table}`)
const TWO_ARGS = [...EFFECTFUL.map(c => c, null)]
for (const row of TWO_ARGS) await query(`SELECT 1 FROM ${row.table}`)
const NO_ARGS = [...EFFECTFUL.map()]
for (const row of NO_ARGS) await query(`SELECT 1 FROM ${row.table}`)
const DESTRUCTURED = [...ROOT.map(({ table }) => ({ table }))]
for (const row of DESTRUCTURED) await query(`SELECT 1 FROM ${row.table}`)
const TWO_PARAMS = [...ROOT.map((c, i) => c)]
for (const row of TWO_PARAMS) await query(`SELECT 1 FROM ${row.table}`)
const NON_BOOLEAN_FILTER = [...ROOT.filter(c => c.kind)]
for (const row of NON_BOOLEAN_FILTER) await query(`SELECT 1 FROM ${row.table}`)
const MISSING_FIELD = [...ROOT.map(c => ({ table: c.nope }))]
for (const row of MISSING_FIELD) await query(`SELECT 1 FROM ${row.table}`)
const FIELD_OF_STRING = [...ROOT.map(c => ({ table: c.table.length }))]
for (const row of FIELD_OF_STRING) await query(`SELECT 1 FROM ${row.table}`)
const OPTIONAL_FIELD = [...ROOT.map(c => ({ table: c?.table }))]
for (const row of OPTIONAL_FIELD) await query(`SELECT 1 FROM ${row.table}`)
const OBJECT_SPREAD = [...ROOT.map(c => ({ ...c }))]
for (const row of OBJECT_SPREAD) await query(`SELECT 1 FROM ${row.table}`)
const COMPUTED_KEY = [...ROOT.map(c => ({ [c.table]: c.table }))]
for (const row of COMPUTED_KEY) await query(`SELECT 1 FROM ${row.table}`)
const TEMPLATE_OF_BOOLEAN = [...ROOT.map(c => ({ table: `${c.live}` }))]
for (const row of TEMPLATE_OF_BOOLEAN) await query(`SELECT 1 FROM ${row.table}`)
const MIXED_COMPARE = [...ROOT.filter(c => c.kind === c.live)]
for (const row of MIXED_COMPARE) await query(`SELECT 1 FROM ${row.table}`)
const NULLISH = [...ROOT.filter(c => c.live ?? true)]
for (const row of NULLISH) await query(`SELECT 1 FROM ${row.table}`)
const LOOSE_EQUALS = [...ROOT.filter(c => c.kind == 'x')]
for (const row of LOOSE_EQUALS) await query(`SELECT 1 FROM ${row.table}`)
const NUMBER_RESULT = [...ROOT.map(c => 1)]
for (const row of NUMBER_RESULT) await query(`SELECT 1 FROM ${row.table}`)
const CONDITION_NOT_BOOLEAN = [...ROOT.map(c => (c.kind ? c : c))]
for (const row of CONDITION_NOT_BOOLEAN) await query(`SELECT 1 FROM ${row.table}`)
const ARRAY_SPREAD_IN_CALLBACK = [...ROOT.flatMap(c => [...[c]])]
for (const row of ARRAY_SPREAD_IN_CALLBACK) await query(`SELECT 1 FROM ${row.table}`)
const OTHER_ROOT = [...LATER.map(c => c)]
for (const row of OTHER_ROOT) await query(`SELECT 1 FROM ${row.table}`)
const CONDITIONAL_ROOT = [...(true ? SECOND : SECOND).map(c => c)]
for (const row of CONDITIONAL_ROOT) await query(`SELECT 1 FROM ${row.table}`)
const NESTED_ROWS = [...ROOT.map(c => [c.table])]
for (const row of NESTED_ROWS) await query(`SELECT 1 FROM ${row.table}`)
const EMPTY_SET = [...ROOT.filter(c => false)]
for (const row of EMPTY_SET) await query(`SELECT 1 FROM ${row.table}`)
const FROM_MUTATED = [...MUTATED.map(c => c)]
for (const row of FROM_MUTATED) await query(`SELECT 1 FROM ${row.table}`)

const HOLEY = [...ROOT.map(c => c), , ]
for (const row of HOLEY) await query(`SELECT 1 FROM ${row.table}`)
declare function build(): { table: string }[]
const CALLED_SPREAD = [...build()]
for (const row of CALLED_SPREAD) await query(`SELECT 1 FROM ${row.table}`)
const COMBINED = [...FILTER_EQ, { table: 'a_votes' }]
for (const row of COMBINED) await query(`SELECT 1 FROM ${row.table}`)

// A filter keeps the root's own objects, so exporting it exports the root too.
export const KEPT = [...ROOT.filter(c => c.live)]
export async function lookupRoot(name: string) {
  const hit = ROOT.find(c => c.table === name)
  if (!hit) return
  await query(`SELECT 1 FROM ${hit.table}`)
}

// Destructuring forms after a found row.
const FOUND = [{ table: 'a_votes', column: 'a_id' }, { table: 'b_votes', column: 'b_id' }]
const SPLIT = [{ table: 'a_votes', column: 'a_id' }]
export async function renamed(name: string) {
  const hit = FOUND.find(c => c.table === name)
  if (!hit) throw new Error('missing')
  const { table: target } = hit
  await query(`SELECT 1 FROM ${target}`)
}
export async function withRest(name: string) {
  const hit = SPLIT.find(c => c.table === name)
  if (!hit) throw new Error('missing')
  const { table, ...rest } = hit
  await query(`SELECT 1 FROM ${table}`, [rest])
}
export async function plainObject(object: { table: string }) {
  const { table } = object
  await query(`SELECT 1 FROM ${table}`)
}

// A method that can write to its root is not a read-only chain.
const FILL_ROOT = [{ table: 'a_votes' }]
const FILLED = [...FILL_ROOT.fill({ table: 'b_votes' }).map(c => c)]
for (const row of FILL_ROOT) await query(`SELECT 1 FROM ${row.table}`)

// A callback that returns a nested object shares it with the root.
const NESTED_ROOT = [{ cfg: { table: 'a_votes' } }]
const SHARED_COPY = [...NESTED_ROOT.map(r => ({ table: r.cfg.table, cfg: r.cfg }))]
SHARED_COPY[0].cfg.table = 'b_votes'
const READ_ONLY = [...NESTED_ROOT.map(r => ({ table: r.cfg.table }))]
for (const row of READ_ONLY) await query(`SELECT 1 FROM ${row.table}`)

// A destructured name that holds an object is not a plain field read.
const WITH_OBJECT = [...NESTED_ROOT.map(r => ({ table: r.cfg.table, config: r.cfg }))]
export async function keepsObject(name: string) {
  const hit = WITH_OBJECT.find(c => c.table === name)
  if (!hit) return
  const { table, config } = hit
  config.table = 'b_votes'
  await query(`SELECT 1 FROM ${table}`)
}

// A callback that writes through its element makes the root unsafe, even
// though the spread is rejected.
const WRITTEN_ROOT = [{ table: 'a_votes' }]
const WRITER = [...WRITTEN_ROOT.map(c => { c.table = 'b_votes'; return c })]
for (const row of WRITTEN_ROOT) await query(`SELECT 1 FROM ${row.table}`)

// A flatMap that returns a field of its element shares the root's objects.
const ITEMS_ROOT = [{ items: [{ table: 'a_votes' }] }]
const FLAT_SHARED = [...ITEMS_ROOT.flatMap(r => r.items)]
FLAT_SHARED[0].table = 'b_votes'
const FLAT_COPY = [...ITEMS_ROOT.flatMap(r => r.items)]
for (const row of FLAT_COPY) await query(`SELECT 1 FROM ${row.table}`)

// Doubling a one-member set stays bounded.
const SEED = ['a']
const DOUBLED = [
  ...SEED.map(x => `${x}${x}`).map(x => `${x}${x}`).map(x => `${x}${x}`).map(x => `${x}${x}`)
    .map(x => `${x}${x}`).map(x => `${x}${x}`).map(x => `${x}${x}`).map(x => `${x}${x}`)
    .map(x => `${x}${x}`).map(x => `${x}${x}`),
]
for (const name of DOUBLED) await query(`SELECT 1 FROM ${name}`)

// A write through a destructured loop element reaches the array.
const LOOP_ROOT = [{ cfg: { table: 'a_votes' } }]
for (const { cfg } of LOOP_ROOT) cfg.table = 'b_votes'
const FROM_LOOP = [...LOOP_ROOT.map(r => ({ table: r.cfg.table }))]
for (const row of FROM_LOOP) await query(`SELECT 1 FROM ${row.table}`)

// The last of two equal keys wins, and a rest parameter is not an element.
const DUPLICATE_KEY = [...ROOT.map(c => ({ table: 'a_votes', table: c.live }))]
for (const row of DUPLICATE_KEY) await query(`SELECT 1 FROM ${row.table}`)
const REST_PARAM = [...ROOT.map((...c) => c)]
for (const row of REST_PARAM) await query(`SELECT 1 FROM ${row.table}`)

// A rejected block body can still return its element, which aliases the root.
const BLOCK_ROOT = [{ table: 'a_votes' }]
const BLOCK_ALIAS = [...BLOCK_ROOT.map(c => { return c })]
BLOCK_ALIAS[0].table = 'b_votes'
const BLOCK_COPY = [...BLOCK_ROOT.map(c => ({ table: c.table }))]
for (const row of BLOCK_COPY) await query(`SELECT 1 FROM ${row.table}`)

// A call under `!` can write through the element.
declare function retarget(row: { table: string }): boolean
const NEGATED_ROOT = [{ table: 'a_votes' }]
const NEGATED = [...NEGATED_ROOT.filter(c => !retarget(c))]
for (const row of NEGATED_ROOT) await query(`SELECT 1 FROM ${row.table}`)

// A projection of primitive fields copies them, so exporting it leaves its root
// and the sibling set built from that root provable.
const PRIM_ROOT = [{ table: 'a_votes' }, { table: 'b_votes' }]
export const PRIM_EXPORTED = [...PRIM_ROOT.map(c => ({ table: c.table }))]
const PRIM_SIBLING = [...PRIM_ROOT.map(c => ({ table: ({ t: c.table }).t }))]
export async function primitiveSibling(name: string) {
  const found = PRIM_SIBLING.find(c => c.table === name)
  if (!found) return
  await query(`SELECT 1 FROM ${found.table}`)
}
// Control: returning the element itself shares it, so an exported copy exports the root.
const ALIAS_ROOT = [{ table: 'a_votes' }, { table: 'b_votes' }]
export const ALIAS_EXPORTED = [...ALIAS_ROOT.map(c => c)]
export async function aliasRoot(name: string) {
  const found = ALIAS_ROOT.find(c => c.table === name)
  if (!found) return
  await query(`SELECT 1 FROM ${found.table}`)
}

// A short-circuit guard reads its right side only when the left does not decide.
const GUARD_ROWS = [
  { table: 'a_votes', kind: 'x', live: true },
  { table: 'b_votes', kind: 'y' },
]
const GUARDED = [...GUARD_ROWS.filter(c => c.kind === 'x' && c.live)]
for (const row of GUARDED) await query(`SELECT 1 FROM ${row.table}`)
const GUARDED_OR = [...GUARD_ROWS.filter(c => c.kind === 'y' || c.live)]
for (const row of GUARDED_OR) await query(`SELECT 1 FROM ${row.table}`)
// Control: the right side is read for the row that has no `live` field.
const UNGUARDED = [...GUARD_ROWS.filter(c => c.kind !== 'x' && c.live)]
for (const row of UNGUARDED) await query(`SELECT 1 FROM ${row.table}`)

// An empty derived set next to a literal row leaves the nonempty list closed.
const WITH_EMPTY = [...EMPTY_SET, { table: 'a_votes' }]
for (const row of WITH_EMPTY) await query(`SELECT 1 FROM ${row.table}`)

// A read-only method on the root does not poison it: FILTER_EQ above still expands.
const SLICED_ROOT = [...ROOT.slice(0)]
for (const row of SLICED_ROOT) await query(`SELECT 1 FROM ${row.table}`)
const CONCATENATED = [...ROOT.concat([]).map(c => c)]
for (const row of CONCATENATED) await query(`SELECT 1 FROM ${row.table}`)
// Control: writing through a copy that aliases the root still makes the root unsafe.
const SLICE_WRITTEN_ROOT = [{ table: 'a_votes' }]
const SLICE_WRITTEN = [...SLICE_WRITTEN_ROOT.slice(0)]
SLICE_WRITTEN[0].table = 'b_votes'
for (const row of SLICE_WRITTEN_ROOT) await query(`SELECT 1 FROM ${row.table}`)

// Each root of an array is aliased on its own: exporting MIXED exports A, not B.
const A = [{ table: 'a_votes', live: true }]
const B = [{ table: 'b_votes' }]
export const MIXED = [...A.filter(c => c.live), ...B.map(c => ({ table: c.table }))]
export async function findInA(name: string) {
  const found = A.find(c => c.table === name)
  if (!found) return
  await query(`SELECT 1 FROM ${found.table}`)
}
export async function findInB(name: string) {
  const found = B.find(c => c.table === name)
  if (!found) return
  await query(`SELECT 1 FROM ${found.table}`)
}

// A destructuring inside a block after the guard reads fields and keeps no alias.
const NESTED = [{ table: 'a_votes', column: 'a_id' }, { table: 'b_votes', column: 'b_id' }]
export async function nestedIf(name: string, flag: boolean) {
  const hit = NESTED.find(c => c.table === name)
  if (!hit) return
  if (flag) {
    const { table, column } = hit
    await query(`SELECT 1 FROM ${table} WHERE ${column} = $1`, [flag])
  }
}
export async function nestedLoop(name: string) {
  const hit = NESTED.find(c => c.table === name)
  if (!hit) return
  for (const _ of [1, 2]) {
    const { table } = hit
    await query(`SELECT 1 FROM ${table}`)
  }
}
export async function nestedKinds(name: string, flag: boolean, items: string[]) {
  const hit = NESTED.find(c => c.table === name)
  if (!hit) return
  if (flag) {
    await query(`SELECT 1 FROM ${hit.table}`)
  } else {
    const { table } = hit
    await query(`SELECT 2 FROM ${table}`)
  }
  try {
    const { table } = hit
    await query(`SELECT 3 FROM ${table}`)
  } catch {
    const { table } = hit
    await query(`SELECT 4 FROM ${table}`)
  } finally {
    const { table } = hit
    await query(`SELECT 5 FROM ${table}`)
  }
  switch (name) {
    case 'a_votes': {
      const { table } = hit
      await query(`SELECT 6 FROM ${table}`)
    }
  }
  while (flag) {
    const { table } = hit
    await query(`SELECT 7 FROM ${table}`)
    break
  }
  do {
    const { table } = hit
    await query(`SELECT 8 FROM ${table}`)
  } while (!flag)
  for (const key in items) {
    const { table } = hit
    await query(`SELECT 9 FROM ${table}`)
  }
  outer: for (;;) {
    const { table } = hit
    await query(`SELECT 10 FROM ${table}`)
    break outer
  }
  for (let i = 0; i < 1; i++) {
    const { table } = hit
    await query(`SELECT 11 FROM ${table}`)
  }
}
// Control: a nested destructured name read outside a template still escapes.
declare function sink(value: string): void
const NESTED_ESCAPE = [{ table: 'a_votes' }]
export async function nestedEscape(name: string, flag: boolean) {
  const hit = NESTED_ESCAPE.find(c => c.table === name)
  if (!hit) return
  if (flag) {
    const { table } = hit
    sink(table)
  }
  await query(`SELECT 1 FROM ${hit.table}`)
}

// A rejected chain over strings shares nothing with its root.
declare function other(name: string): boolean
const NAMES = ['a_votes', 'b_votes']
const SORTED = [...NAMES.filter(n => other(n)).sort()]
for (const name of SORTED) await query(`SELECT 1 FROM ${name}`)
for (const name of NAMES) await query(`SELECT 1 FROM ${name}`)
// Control: a rejected chain over objects can still write through its element.
const OBJECT_NAMES = [{ table: 'a_votes' }]
const OBJECT_SORTED = [...OBJECT_NAMES.filter(n => other(n.table)).sort()]
for (const row of OBJECT_NAMES) await query(`SELECT 1 FROM ${row.table}`)

// A callback handed the array can replace its strings, so the strings root stays unsafe.
const REWRITTEN = ['a_votes']
const REWRITER = [...REWRITTEN.filter((n, i, source) => { source[i] = 'b_votes'; return true })]
for (const name of REWRITTEN) await query(`SELECT 1 FROM ${name}`)

// A `var` alias outlives its block, so a write after the block reaches the array.
const HOISTED_ROOT = [{ key: 'x', cfg: { table: 'a_votes' } }]
export async function hoisted(flag: boolean) {
  const hit = HOISTED_ROOT.find(c => c.key === 'x')
  if (!hit) return
  if (flag) {
    var { cfg } = hit
  }
  cfg.table = 'b_votes'
}
const HOISTED_COPY = [...HOISTED_ROOT.map(r => r.cfg.table)]
for (const name of HOISTED_COPY) await query(`SELECT 1 FROM ${name}`)

// A tuple annotation on a copy of a derived set still types its indexed access.
const TUPLE_BASE = ['a_votes']
const TUPLE_DERIVED = [...TUPLE_BASE.map(x => x)] as ['a_votes']
const TUPLE_COPY: readonly ['a_votes'] = [...TUPLE_DERIVED]
export async function tupleParam(table: (typeof TUPLE_COPY)[number]) {
  await query(`SELECT 1 FROM ${table}`)
}

const SWITCH_ROWS = [{ table: 'a_votes', column: 'a_id' }, { table: 'b_votes', column: 'b_id' }] as const
for (const row of SWITCH_ROWS) {
  switch (row.table) {
    case 'a_votes':
      query(`SELECT ${row.column} FROM ${row.table}`)
      break
  }
}

declare function inspectRow(row: object): string
const ESCAPING_ROWS = [{ table: 'a_votes' }]
for (const row of ESCAPING_ROWS) {
  switch (inspectRow(row)) {
    case 'a_votes':
      query(`SELECT 1 FROM ${row.table}`)
      break
  }
}

const GUARDED_TABLES = ['a_votes', 'b_votes'] as const
for (const table of GUARDED_TABLES) {
  if (table === 'a_votes') {
    ;(() => query(`SELECT 1 FROM ${table}`))()
    ;(function () { query(`SELECT 1 FROM ${table}`) })()
    const deferred = () => query(`SELECT 1 FROM ${table}`)
    deferred()
  }
}

declare function relay(strings: TemplateStringsArray, value: unknown): void
const TAGGED_ROOT = [{ table: 'a_votes' }]
for (const row of TAGGED_ROOT) relay`${row}`
for (const r of TAGGED_ROOT) query(`SELECT 1 FROM ${r.table}`)
const TAGGED_COPY = [...TAGGED_ROOT.map(c => ({ table: c.table }))]
for (const r of TAGGED_COPY) query(`SELECT 1 FROM ${r.table}`)

const FIELD_ROOT = [{ table: 'a_votes' }]
for (const row of FIELD_ROOT) relay`${row.table}`
for (const r of FIELD_ROOT) query(`SELECT 1 FROM ${r.table}`)

for (const table of ['a_votes', 'b_votes'] as const) {
  if (table === 'a_votes') {
    ;(() => query(`SELECT 1 FROM ${table}`))()
  }
}
for (const row of [{ table: 'a_votes' }]) {
  relay`${row}`
  query(`SELECT 1 FROM ${row.table}`)
}

const DESTRUCTURED_TAG_ROWS = [{ table: 'a_votes', column: 'a_id' }, { table: 'b_votes', column: 'b_id' }] as const
for (const { table, column } of DESTRUCTURED_TAG_ROWS) {
  relay`${column}`
  query(`SELECT ${column} FROM ${table}`)
}

const DERIVED_TAG_STRINGS = [...DESTRUCTURED_TAG_ROWS.map(r => r.table)]
for (const table of DERIVED_TAG_STRINGS) {
  relay`${table}`
  query(`SELECT 1 FROM ${table}`)
}

const NESTED_TAG_ROOT = [{ key: 'x', cfg: { table: 'a_votes' } }]
for (const { cfg } of NESTED_TAG_ROOT) relay`${cfg}`
const NESTED_TAG_COPY = [...NESTED_TAG_ROOT.map(r => r.cfg.table)]
for (const name of NESTED_TAG_COPY) query(`SELECT 1 FROM ${name}`)

const NESTED_MEMBER_TAG_ROOT = [{ key: 'x', cfg: { table: 'a_votes' } }]
for (const row of NESTED_MEMBER_TAG_ROOT) relay`${row.cfg}`
const NESTED_MEMBER_TAG_COPY = [...NESTED_MEMBER_TAG_ROOT.map(r => r.cfg.table)]
for (const name of NESTED_MEMBER_TAG_COPY) query(`SELECT 1 FROM ${name}`)

const FIND_TAG_ROWS = [{ table: 'a_votes', column: 'a_id' }] as const
export async function findTagField(name: string) {
  const hit = FIND_TAG_ROWS.find(c => c.table === name)
  if (!hit) return
  const { table, column } = hit
  relay`${column}`
  await query(`SELECT ${column} FROM ${table}`)
}

for (const table of ['a_votes', 'b_votes']) {
  query(`SELECT 1 FROM ${table}`)
}

export async function nestedLet(name: string, flag: boolean) {
  const hit = FOUND.find(c => c.table === name)
  if (!hit) return
  if (flag) {
    let { table } = hit
    void `${table}`
  }
  await query(`SELECT 1 FROM ${hit.table}`)
}
