import { equal } from 'node:assert/strict'

function verify() { equal(1, 1) }
function noop() {}
function run(callback = noop) { callback() }
const bound = run.bind(null)
const table = { group: [bound] } as const

export function explicit() { run(verify) }
export function omitted() { run() }
export function hidden(args) { run(...args) }

function supply(fn) { fn(verify) }
function omit(fn) { fn() }
declare const args: unknown[]
function spread(fn) { fn(...args) }

export function tableExplicit(key: keyof typeof table) {
  for (const member of table[key]) supply(member)
}
export function tableOmitted(key: keyof typeof table) {
  for (const member of table[key]) omit(member)
}
export function tableHidden(key: keyof typeof table) {
  for (const member of table[key]) spread(member)
}
