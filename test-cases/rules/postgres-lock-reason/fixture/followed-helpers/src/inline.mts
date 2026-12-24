// A built object is judged like the same literal written inline: this file
// and `built.mts` match line for line, and so do their findings.
import { advisoryLock, beginTransaction, cursorRows, namedRows, transaction, tryLock, type TransactionQuery } from '@app/db'
import { bareLeaf, unreadLeaf, writeLeaf } from './built-leaves.mts'

type Options = { query?: TransactionQuery }
declare function filter(): string
declare function outside(): TransactionQuery

async function key(query: TransactionQuery) {
  // inline: { query }
  await advisoryLock('nightly billing', { query })
}

async function locked(query: TransactionQuery) {
  // inline: { query }
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query })
}

async function unlocked(query: TransactionQuery) {
  // inline: { query }
  await cursorRows('SELECT id FROM jobs', { query })
}

async function undeclared(query: TransactionQuery) {
  // inline: { query }
  await tryLock('nightly billing', { query })
}

async function second(query: TransactionQuery) {
  // inline: { query }
  await namedRows('claim jobs', 'SELECT id FROM jobs FOR UPDATE', { query })
}

async function dynamic(query: TransactionQuery) {
  // inline: { query }
  await namedRows('claim', `SELECT ${filter()}`, { query })
}

async function arrow(query: TransactionQuery) {
  // inline: { query }
  await transaction({ query }, async (inner) => {
    await inner('SELECT id FROM jobs FOR UPDATE')
  })
}

async function classic(query: TransactionQuery) {
  // inline: { query }
  await transaction({ query }, async function (inner) {
    await inner('SELECT id FROM jobs FOR UPDATE')
  })
}

async function added(options: Options, query: TransactionQuery) {
  // inline: { ...options, query }
  await transaction({ ...options, query }, async (inner) => {
    await inner('SELECT id FROM jobs FOR UPDATE')
  })
}

async function spread(options: Options, query: TransactionQuery) {
  // inline: { ...options }
  await transaction({ ...options }, async (inner) => {
    await inner('SELECT id FROM jobs FOR UPDATE')
  })
}

async function twoSpreads(defaults: Options, options: Options, query: TransactionQuery) {
  // inline: { ...defaults, ...options }
  await transaction({ ...defaults, ...options }, async (inner) => {
    await inner('SELECT id FROM jobs FOR UPDATE')
  })
}

async function spreadAfter(defaults: Options, query: TransactionQuery) {
  // inline: { query, ...defaults }
  await transaction({ query, ...defaults }, async (inner) => {
    await inner('SELECT id FROM jobs FOR UPDATE')
  })
}

async function written(query: TransactionQuery) {
  // inline: { query }
  await writeLeaf({ query })
}

async function bare(query: TransactionQuery) {
  // inline: { query }
  await bareLeaf({ query })
}

async function unread(query: TransactionQuery) {
  // inline: { query }
  await unreadLeaf({ query })
}

async function afterSpread(rest: string[], query: TransactionQuery) {
  // inline: { query }
  await writeLeaf(...rest, { query })
}

async function relabelled(query: TransactionQuery) {
  // inline: { query }
  await writeLeaf({ query, label: 'claim' })
}

async function overridden(query: TransactionQuery) {
  // inline: { query }
  await transaction({ query, query: outside() }, async (inner) => { await inner('SELECT id FROM jobs FOR UPDATE') })
}

export async function keyCall() {
  await using query = await beginTransaction()
  await key(query)
}

export async function lockedCall() {
  await using query = await beginTransaction()
  await locked(query)
}

export async function unlockedCall() {
  await using query = await beginTransaction()
  await unlocked(query)
}

export async function undeclaredCall() {
  await using query = await beginTransaction()
  await undeclared(query)
}

export async function secondCall() {
  await using query = await beginTransaction()
  await second(query)
}

export async function dynamicCall() {
  await using query = await beginTransaction()
  await dynamic(query)
}

export async function arrowCall() {
  await using query = await beginTransaction()
  await arrow(query)
}

export async function classicCall() {
  await using query = await beginTransaction()
  await classic(query)
}

export async function addedCall() {
  await using query = await beginTransaction()
  await added({ query }, query)
}

export async function spreadCall() {
  await using query = await beginTransaction()
  await spread({ query }, query)
}

export async function twoSpreadsCall() {
  await using query = await beginTransaction()
  await twoSpreads({}, { query }, query)
}

export async function spreadAfterCall() {
  await using query = await beginTransaction()
  await spreadAfter({ query }, query)
}

export async function writtenCall() {
  await using query = await beginTransaction()
  await written(query)
}

export async function bareCall() {
  await using query = await beginTransaction()
  await bare(query)
}

export async function unreadCall() {
  await using query = await beginTransaction()
  await unread(query)
}

export async function afterSpreadCall() {
  await using query = await beginTransaction()
  await afterSpread([], query)
}

export async function relabelledCall() {
  await using query = await beginTransaction()
  await relabelled(query)
}

export async function overriddenCall() {
  await using query = await beginTransaction()
  await overridden(query)
}

export async function openedLocked() {
  await using query = await beginTransaction()
  // inline: { query }
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query })
}

export async function openedKey() {
  await using query = await beginTransaction()
  // inline: { query }
  await advisoryLock('nightly billing', { query })
}
