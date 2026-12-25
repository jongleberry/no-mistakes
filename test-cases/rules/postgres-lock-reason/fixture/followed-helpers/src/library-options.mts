// Each way a helper passes its options to a declared function, without and with
// a lock, called with the transaction itself and with an options object.
import { beginTransaction, cursorRows, type TransactionQuery } from '@app/db'

type Options = { query?: TransactionQuery; label?: string }

async function wholeFreePositional(options: Options) {
  await cursorRows('SELECT id FROM jobs', options)
}

async function wholeFreeObject(options: Options) {
  await cursorRows('SELECT id FROM jobs', options)
}

async function wholeLockedPositional(options: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', options)
}

async function wholeLockedObject(options: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', options)
}

async function fallbackFreePositional(options: Options) {
  await cursorRows('SELECT id FROM jobs', options ?? {})
}

async function fallbackFreeObject(options: Options) {
  await cursorRows('SELECT id FROM jobs', options ?? {})
}

async function fallbackLockedPositional(options: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', options ?? {})
}

async function fallbackLockedObject(options: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', options ?? {})
}

async function restFreePositional(options: Options) {
  const { label, ...rest } = options
  await cursorRows('SELECT id FROM jobs', rest)
}

async function restFreeObject(options: Options) {
  const { label, ...rest } = options
  await cursorRows('SELECT id FROM jobs', rest)
}

async function restLockedPositional(options: Options) {
  const { label, ...rest } = options
  await cursorRows('SELECT id FROM jobs FOR UPDATE', rest)
}

async function restLockedObject(options: Options) {
  const { label, ...rest } = options
  await cursorRows('SELECT id FROM jobs FOR UPDATE', rest)
}

async function takenFreePositional(options: Options) {
  const { query, ...rest } = options
  await cursorRows('SELECT id FROM jobs', rest)
}

async function takenFreeObject(options: Options) {
  const { query, ...rest } = options
  await cursorRows('SELECT id FROM jobs', rest)
}

async function takenLockedPositional(options: Options) {
  const { query, ...rest } = options
  await cursorRows('SELECT id FROM jobs FOR UPDATE', rest)
}

async function takenLockedObject(options: Options) {
  const { query, ...rest } = options
  await cursorRows('SELECT id FROM jobs FOR UPDATE', rest)
}

async function memberFreePositional(options: Options) {
  await cursorRows('SELECT id FROM jobs', { query: options.query })
}

async function memberFreeObject(options: Options) {
  await cursorRows('SELECT id FROM jobs', { query: options.query })
}

async function memberLockedPositional(options: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query: options.query })
}

async function memberLockedObject(options: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query: options.query })
}

async function namedFreePositional(options: Options) {
  await cursorRows('SELECT id FROM jobs', { query: options.query, name: options.label })
}

async function namedFreeObject(options: Options) {
  await cursorRows('SELECT id FROM jobs', { query: options.query, name: options.label })
}

async function namedLockedPositional(options: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query: options.query, name: options.label })
}

async function namedLockedObject(options: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query: options.query, name: options.label })
}

async function destructuredFreePositional({ query, label }: Options) {
  await cursorRows('SELECT id FROM jobs', { query, label })
}

async function destructuredFreeObject({ query, label }: Options) {
  await cursorRows('SELECT id FROM jobs', { query, label })
}

async function destructuredLockedPositional({ query, label }: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query, label })
}

async function destructuredLockedObject({ query, label }: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { query, label })
}

async function spreadFreePositional(options: Options) {
  await cursorRows('SELECT id FROM jobs', { ...options })
}

async function spreadFreeObject(options: Options) {
  await cursorRows('SELECT id FROM jobs', { ...options })
}

async function spreadLockedPositional(options: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { ...options })
}

async function spreadLockedObject(options: Options) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', { ...options })
}

async function besideFreePositional(options: Options, id: string) {
  await cursorRows('SELECT id FROM jobs', options, id)
}

async function besideFreeObject(options: Options, id: string) {
  await cursorRows('SELECT id FROM jobs', options, id)
}

async function besideLockedPositional(options: Options, id: string) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', options, id)
}

async function besideLockedObject(options: Options, id: string) {
  await cursorRows('SELECT id FROM jobs FOR UPDATE', options, id)
}

export async function wholeFreePositionalCall() {
  await using query = await beginTransaction()
  await wholeFreePositional(query)
}

export async function wholeFreeObjectCall() {
  await using query = await beginTransaction()
  await wholeFreeObject({ query })
}

export async function wholeLockedPositionalCall() {
  await using query = await beginTransaction()
  await wholeLockedPositional(query)
}

export async function wholeLockedObjectCall() {
  await using query = await beginTransaction()
  await wholeLockedObject({ query })
}

export async function fallbackFreePositionalCall() {
  await using query = await beginTransaction()
  await fallbackFreePositional(query)
}

export async function fallbackFreeObjectCall() {
  await using query = await beginTransaction()
  await fallbackFreeObject({ query })
}

export async function fallbackLockedPositionalCall() {
  await using query = await beginTransaction()
  await fallbackLockedPositional(query)
}

export async function fallbackLockedObjectCall() {
  await using query = await beginTransaction()
  await fallbackLockedObject({ query })
}

export async function restFreePositionalCall() {
  await using query = await beginTransaction()
  await restFreePositional(query)
}

export async function restFreeObjectCall() {
  await using query = await beginTransaction()
  await restFreeObject({ query })
}

export async function restLockedPositionalCall() {
  await using query = await beginTransaction()
  await restLockedPositional(query)
}

export async function restLockedObjectCall() {
  await using query = await beginTransaction()
  await restLockedObject({ query })
}

export async function takenFreePositionalCall() {
  await using query = await beginTransaction()
  await takenFreePositional(query)
}

export async function takenFreeObjectCall() {
  await using query = await beginTransaction()
  await takenFreeObject({ query })
}

export async function takenLockedPositionalCall() {
  await using query = await beginTransaction()
  await takenLockedPositional(query)
}

export async function takenLockedObjectCall() {
  await using query = await beginTransaction()
  await takenLockedObject({ query })
}

export async function memberFreePositionalCall() {
  await using query = await beginTransaction()
  await memberFreePositional(query)
}

export async function memberFreeObjectCall() {
  await using query = await beginTransaction()
  await memberFreeObject({ query })
}

export async function memberLockedPositionalCall() {
  await using query = await beginTransaction()
  await memberLockedPositional(query)
}

export async function memberLockedObjectCall() {
  await using query = await beginTransaction()
  await memberLockedObject({ query })
}

export async function namedFreePositionalCall() {
  await using query = await beginTransaction()
  await namedFreePositional(query)
}

export async function namedFreeObjectCall() {
  await using query = await beginTransaction()
  await namedFreeObject({ query })
}

export async function namedLockedPositionalCall() {
  await using query = await beginTransaction()
  await namedLockedPositional(query)
}

export async function namedLockedObjectCall() {
  await using query = await beginTransaction()
  await namedLockedObject({ query })
}

export async function destructuredFreePositionalCall() {
  await using query = await beginTransaction()
  await destructuredFreePositional(query)
}

export async function destructuredFreeObjectCall() {
  await using query = await beginTransaction()
  await destructuredFreeObject({ query })
}

export async function destructuredLockedPositionalCall() {
  await using query = await beginTransaction()
  await destructuredLockedPositional(query)
}

export async function destructuredLockedObjectCall() {
  await using query = await beginTransaction()
  await destructuredLockedObject({ query })
}

export async function spreadFreePositionalCall() {
  await using query = await beginTransaction()
  await spreadFreePositional(query)
}

export async function spreadFreeObjectCall() {
  await using query = await beginTransaction()
  await spreadFreeObject({ query })
}

export async function spreadLockedPositionalCall() {
  await using query = await beginTransaction()
  await spreadLockedPositional(query)
}

export async function spreadLockedObjectCall() {
  await using query = await beginTransaction()
  await spreadLockedObject({ query })
}

export async function besideFreePositionalCall(label: string, id: string) {
  await using query = await beginTransaction()
  await besideFreePositional(query, id)
}

export async function besideFreeObjectCall(label: string, id: string) {
  await using query = await beginTransaction()
  await besideFreeObject({ query }, id)
}

export async function besideLockedPositionalCall(label: string, id: string) {
  await using query = await beginTransaction()
  await besideLockedPositional(query, id)
}

export async function besideLockedObjectCall(label: string, id: string) {
  await using query = await beginTransaction()
  await besideLockedObject({ query }, id)
}
