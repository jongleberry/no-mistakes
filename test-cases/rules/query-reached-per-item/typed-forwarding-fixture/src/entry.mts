import type { TransactionQuery } from './types.mts'
import { writeCache } from './database.mts'

async function typedLeaf(executor: TransactionQuery) {
  for (const table of ['alpha', 'beta']) {
    await executor(`UPDATE ${table} SET forwarded = true`)
  }
}

async function forwardTyped(executor: TransactionQuery) {
  await typedLeaf(executor)
}

export async function forwardedTyped(
  ids: string[],
  begin: () => Promise<TransactionQuery>,
) {
  const executor = await begin()
  await forwardTyped(executor)
}

type UntypedQuery = (sql: string) => Promise<unknown>

async function spellingLeaf(query: UntypedQuery) {
  for (const table of ['alpha', 'beta']) {
    await query(`UPDATE ${table} SET forwarded = true`)
  }
}

async function forwardSpelling(query: UntypedQuery) {
  await spellingLeaf(query)
}

export async function forwardedSpelling(
  ids: string[],
  begin: () => Promise<UntypedQuery>,
) {
  const query = await begin()
  await forwardSpelling(query)
}

async function untypedLeaf(run: UntypedQuery) {
  for (const table of ['alpha', 'beta']) {
    await run(`UPDATE ${table} SET forwarded = true`)
  }
}

async function forwardUntyped(run: UntypedQuery) {
  await untypedLeaf(run)
}

export async function forwardedUntyped(
  ids: string[],
  begin: () => Promise<UntypedQuery>,
) {
  const run = await begin()
  await forwardUntyped(run)
}

function walk(run: TransactionQuery) {
  for (const id of ['a', 'b']) {
    run(id)
  }
}

export function cachedWalk() {
  walk(writeCache)
}

const log = console.log

export function loggedWalk() {
  walk(console.log)
}

export function aliasedLoggedWalk() {
  walk(log)
}

export function postgresWalk(make: () => TransactionQuery) {
  walk(make())
}

export function shadowedConsoleWalk(make: () => TransactionQuery) {
  const console = {
    log: make(),
  }
  const shadowed = console.log
  walk(shadowed)
}

export function reassignedConsoleWalk(make: () => TransactionQuery) {
  let reassigned = console.log
  reassigned = make()
  walk(reassigned)
}

export function conditionalLoggedWalk(flag: boolean) {
  const chosen = flag ? console.log : log
  walk(chosen)
}


export function conditionalMixedWalk(flag: boolean, make: () => TransactionQuery) {
  const mixed = flag ? console.log : make()
  walk(mixed)
}

export function optionalLoggedWalk() {
  walk(console?.log)
}

export function nullishLoggedWalk() {
  walk(log ?? console.log)
}

export function shortCircuitLoggedWalk(flag: boolean) {
  walk(flag && console.log)
}


export function orLoggedWalk() {
  walk(log || console.log)
}


export function deepAliasedLoggedWalk() {
  const first = console.log
  const second = first
  const third = second
  const fourth = third
  walk(fourth)
}


async function noopLeaf(run: UntypedQuery) {
  void run
}

async function forwardMaybe(flag: boolean, run: UntypedQuery) {
  const selected = flag ? typedLeaf : noopLeaf
  await selected(run)
  for (const table of ['alpha', 'beta']) {
    await run(`UPDATE ${table} SET forwarded = true`)
  }
}

export async function forwardedMaybe(
  flag: boolean,
  begin: () => Promise<UntypedQuery>,
) {
  const run = await begin()
  await forwardMaybe(flag, run)
}
