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
