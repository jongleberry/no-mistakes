// Each way a helper passes its transaction to a declared function, without and
// with a lock, called with the transaction itself and with an options object.
import { beginTransaction, cursorRows, type TransactionQuery } from '@app/db'

type Options = { query?: TransactionQuery; label?: string }

async function bareFreePositional(query: TransactionQuery) {
  await cursorRows('SELECT id FROM jobs', query)
}

async function bareFreeObject(query: TransactionQuery) {
  await cursorRows('SELECT id FROM jobs', query)
}

async function bareLockedPositional(query: TransactionQuery) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', query)
}

async function bareLockedObject(query: TransactionQuery) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', query)
}

async function wrappedFreePositional(query: TransactionQuery) {
  await cursorRows('SELECT id FROM jobs', { query })
}

async function wrappedFreeObject(query: TransactionQuery) {
  await cursorRows('SELECT id FROM jobs', { query })
}

async function wrappedLockedPositional(query: TransactionQuery) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query })
}

async function wrappedLockedObject(query: TransactionQuery) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query })
}

async function labelledFreePositional(query: TransactionQuery, label: string) {
  await cursorRows('SELECT id FROM jobs', { query, label })
}

async function labelledFreeObject(query: TransactionQuery, label: string) {
  await cursorRows('SELECT id FROM jobs', { query, label })
}

async function labelledLockedPositional(query: TransactionQuery, label: string) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query, label })
}

async function labelledLockedObject(query: TransactionQuery, label: string) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query, label })
}

async function limitedFreePositional(query: TransactionQuery, limit: number) {
  await cursorRows('SELECT id FROM jobs', query, limit)
}

async function limitedFreeObject(query: TransactionQuery, limit: number) {
  await cursorRows('SELECT id FROM jobs', query, limit)
}

async function limitedLockedPositional(query: TransactionQuery, limit: number) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', query, limit)
}

async function limitedLockedObject(query: TransactionQuery, limit: number) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', query, limit)
}

async function sizedFreePositional(query: TransactionQuery, options: Options) {
  await cursorRows('SELECT id FROM jobs', query, options.label)
}

async function sizedFreeObject(query: TransactionQuery, options: Options) {
  await cursorRows('SELECT id FROM jobs', query, options.label)
}

async function sizedLockedPositional(query: TransactionQuery, options: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', query, options.label)
}

async function sizedLockedObject(query: TransactionQuery, options: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', query, options.label)
}

async function otherFreePositional(query: TransactionQuery, filter: Options) {
  await cursorRows('SELECT id FROM jobs', filter)
}

async function otherFreeObject(query: TransactionQuery, filter: Options) {
  await cursorRows('SELECT id FROM jobs', filter)
}

async function otherLockedPositional(query: TransactionQuery, filter: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', filter)
}

async function otherLockedObject(query: TransactionQuery, filter: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', filter)
}

export async function bareFreePositionalCall() {
  await using query = await beginTransaction()
  await bareFreePositional(query)
}

export async function bareFreeObjectCall() {
  await using query = await beginTransaction()
  await bareFreeObject({ query })
}

export async function bareLockedPositionalCall() {
  await using query = await beginTransaction()
  await bareLockedPositional(query)
}

export async function bareLockedObjectCall() {
  await using query = await beginTransaction()
  await bareLockedObject({ query })
}

export async function wrappedFreePositionalCall() {
  await using query = await beginTransaction()
  await wrappedFreePositional(query)
}

export async function wrappedFreeObjectCall() {
  await using query = await beginTransaction()
  await wrappedFreeObject({ query })
}

export async function wrappedLockedPositionalCall() {
  await using query = await beginTransaction()
  await wrappedLockedPositional(query)
}

export async function wrappedLockedObjectCall() {
  await using query = await beginTransaction()
  await wrappedLockedObject({ query })
}

export async function labelledFreePositionalCall(label: string, id: string) {
  await using query = await beginTransaction()
  await labelledFreePositional(query, label)
}

export async function labelledFreeObjectCall(label: string, id: string) {
  await using query = await beginTransaction()
  await labelledFreeObject({ query }, label)
}

export async function labelledLockedPositionalCall(label: string, id: string) {
  await using query = await beginTransaction()
  await labelledLockedPositional(query, label)
}

export async function labelledLockedObjectCall(label: string, id: string) {
  await using query = await beginTransaction()
  await labelledLockedObject({ query }, label)
}

export async function limitedFreePositionalCall() {
  await using query = await beginTransaction()
  await limitedFreePositional(query, 10)
}

export async function limitedFreeObjectCall() {
  await using query = await beginTransaction()
  await limitedFreeObject({ query }, 10)
}

export async function limitedLockedPositionalCall() {
  await using query = await beginTransaction()
  await limitedLockedPositional(query, 10)
}

export async function limitedLockedObjectCall() {
  await using query = await beginTransaction()
  await limitedLockedObject({ query }, 10)
}

export async function sizedFreePositionalCall() {
  await using query = await beginTransaction()
  await sizedFreePositional(query, {})
}

export async function sizedFreeObjectCall() {
  await using query = await beginTransaction()
  await sizedFreeObject({ query }, {})
}

export async function sizedLockedPositionalCall() {
  await using query = await beginTransaction()
  await sizedLockedPositional(query, {})
}

export async function sizedLockedObjectCall() {
  await using query = await beginTransaction()
  await sizedLockedObject({ query }, {})
}

export async function otherFreePositionalCall() {
  await using query = await beginTransaction()
  await otherFreePositional(query, {})
}

export async function otherFreeObjectCall() {
  await using query = await beginTransaction()
  await otherFreeObject({ query }, {})
}

export async function otherLockedPositionalCall() {
  await using query = await beginTransaction()
  await otherLockedPositional(query, {})
}

export async function otherLockedObjectCall() {
  await using query = await beginTransaction()
  await otherLockedObject({ query }, {})
}
