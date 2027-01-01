import { beginTransaction, read, write, type QueryExecutor, type TransactionQuery } from '@db/psql'
import type { OpaqueOptions, QueryOptions } from '@db/psql/types'

type UnsafeOptions = { query?: (input: string) => unknown }

export async function requiredProperty(options: QueryOptions) {
  const run = options.query ?? write
  await run('SELECT id FROM required_property OFFSET 1')
}

export async function optionalProperty(options?: QueryOptions) {
  const run = options?.query ?? write
  await run('SELECT id FROM optional_property OFFSET 1')
}

export async function defaultedProperty(options: QueryOptions = {}) {
  const run = options.query ?? write
  await run('SELECT id FROM defaulted_property OFFSET 1')
}

export async function borrowedProperty(options: { borrowedQuery?: TransactionQuery }) {
  await using owned = options.borrowedQuery ? undefined : await beginTransaction()
  const run = options.borrowedQuery ?? owned!
  await run('SELECT id FROM borrowed_property OFFSET 1')
}

export async function mutableProperty(options: QueryOptions) {
  let run = options.query ?? write
  await run('SELECT id FROM mutable_property OFFSET 1')
}

export async function reassignedProperty(options: QueryOptions, replacement: QueryExecutor) {
  options.query = replacement
  const run = options.query ?? write
  await run('SELECT id FROM reassigned_property OFFSET 1')
}

export async function earlyReturnWrite(options: QueryOptions, replacement: QueryExecutor, flag: boolean) {
  if (!flag) return
  options.query = replacement
  const run = options.query ?? write
  await run('SELECT id FROM early_return_write OFFSET 1')
}

export async function spreadCopy(options: QueryOptions) {
  const copied = { ...options }
  const run = copied.query ?? write
  await run('SELECT id FROM spread_copy OFFSET 1')
}

export async function unsafeProperty(options: UnsafeOptions) {
  const run = options.query ?? write
  await run('SELECT id FROM unsafe_property OFFSET 1')
}

export async function opaqueReexport(options: OpaqueOptions) {
  const run = options.query ?? write
  await run('SELECT id FROM opaque_reexport OFFSET 1')
}

export async function destructuredUnsafe(options: UnsafeOptions) {
  const { query: run = write } = options
  await run('SELECT id FROM destructured_unsafe OFFSET 1')
}

export async function conditionalFallback(options: QueryOptions) {
  const fallback = options.query ?? write
  const run = options.readOnly === false ? write : fallback
  await run('SELECT id FROM conditional_fallback OFFSET 1')
}

export async function logicalOr(options: QueryOptions) {
  const run = options.query || read
  await run('SELECT id FROM logical_or OFFSET 1')
}

type Row = { id: string }

export async function directConditional(flag: boolean) {
  const run = flag ? write : read
  await run('SELECT id FROM direct_conditional OFFSET 1')
}

export async function inlineProperty(options: QueryOptions) {
  await (options.query ?? write)<Row>('SELECT id FROM inline_property OFFSET 1')
}

export async function inlineConditional(flag: boolean) {
  await (flag ? write : read)<Row>('SELECT id FROM inline_conditional OFFSET 1')
}

export async function conditionalProperty(options: QueryOptions, flag: boolean) {
  const run = flag ? options.query : write
  await run('SELECT id FROM conditional_property OFFSET 1')
}

type RequiredOptions = { query: QueryExecutor }

export async function conditionalRequiredProperty(options: RequiredOptions, flag: boolean) {
  const run = flag ? options.query : write
  await run('SELECT id FROM conditional_required_property OFFSET 1')
}

type MaybeQueryOptions = { query: QueryExecutor | undefined }

export async function fallbackUnionProperty(options: MaybeQueryOptions) {
  const run = options.query ?? write
  await run('SELECT id FROM fallback_union_property OFFSET 1')
}

export async function conditionalUnionProperty(options: MaybeQueryOptions, flag: boolean) {
  const run = flag ? options.query : write
  await run('SELECT id FROM conditional_union_property OFFSET 1')
}

export async function computedProperty(options: QueryOptions) {
  const run = options['query'] ?? write
  await run('SELECT id FROM computed_property OFFSET 1')
}
