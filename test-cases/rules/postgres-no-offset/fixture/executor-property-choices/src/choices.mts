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

export async function guardedNullableExecutor(query: QueryExecutor | null) {
  if (!query) return
  await query('SELECT id FROM guarded_nullable_executor OFFSET 1')
}

export async function optionalPropertyCall(options: MaybeQueryOptions) {
  await options.query?.('SELECT id FROM optional_property_call OFFSET 1')
}

export async function directNullablePropertyCall(options: MaybeQueryOptions) {
  await options.query('SELECT id FROM direct_nullable_property_call OFFSET 1')
}

export async function guardedOptionalProperty(options: { query?: QueryExecutor }) {
  if (!options.query) return
  await options.query('SELECT id FROM guarded_optional_property OFFSET 1')
}

type NullableQueryOptions = { query: QueryExecutor | null }

export async function assertedNullableProperty(options: NullableQueryOptions) {
  await options.query!('SELECT id FROM asserted_nullable_property OFFSET 1')
}

export async function selfTestedConditionalProperty(options?: NullableQueryOptions) {
  const run = options?.query ? options?.query : write
  await run('SELECT id FROM self_tested_conditional_property OFFSET 1')
}

export async function guardedNullableClient(client: { query: QueryExecutor } | null) {
  if (client) await client.query('SELECT id FROM guarded_nullable_client OFFSET 1')
}

type FallbackProperties = { a?: QueryExecutor; b?: QueryExecutor }

export async function chainedFallbackProperties(options: FallbackProperties) {
  const run = options.a ?? options.b ?? write
  await run('SELECT id FROM chained_fallback_properties OFFSET 1')
}

export async function incompleteChainedFallbackProperties(options: FallbackProperties) {
  const run = options.a ?? options.b
  await run('SELECT id FROM incomplete_chained_fallback_properties OFFSET 1')
}

export async function negatedSelfTestedConditionalProperty(options?: NullableQueryOptions) {
  const run = !options?.query ? write : options?.query
  await run('SELECT id FROM negated_self_tested_conditional_property OFFSET 1')
}

type BorrowedQueryOptions = { borrowedQuery: QueryExecutor }

export async function unguardedOptionalObjectConditionalProperty(
  flag: boolean,
  options?: BorrowedQueryOptions,
) {
  const run = flag ? options?.borrowedQuery : write
  await run('SELECT id FROM unguarded_optional_object_conditional_property OFFSET 1')
}

export async function selfTestedOptionalObjectConditionalProperty(options?: BorrowedQueryOptions) {
  const run = options?.borrowedQuery ? options?.borrowedQuery : write
  await run('SELECT id FROM self_tested_optional_object_conditional_property OFFSET 1')
}

type NestedExecutorOptions = { nested: { borrowedQuery?: QueryExecutor } }

export async function reassignedNestedProperty(
  options: NestedExecutorOptions,
  replacement: QueryExecutor,
) {
  options.nested.borrowedQuery = replacement
  const run = options.nested.borrowedQuery ?? write
  await run('SELECT id FROM reassigned_nested_property OFFSET 1')
}

export async function conditionalAbsentArm(options: QueryOptions | undefined, flag: boolean) {
  const run = flag ? options?.query : write
  await run('SELECT id FROM conditional_absent_arm OFFSET 1')
}

export async function assertedConditionalAbsentArm(options: QueryOptions | undefined, flag: boolean) {
  const run = flag ? options?.query : write
  await run!('SELECT id FROM asserted_conditional_absent_arm OFFSET 1')
}

export async function rightOperandAbsentArm(options: QueryOptions | undefined) {
  const run = write ?? options?.query
  await run('SELECT id FROM right_operand_absent_arm OFFSET 1')
}

export async function truthinessGuardedChosenProperty(options?: QueryOptions) {
  const run = options?.query
  if (run) await run('SELECT id FROM truthiness_guarded_chosen_property OFFSET 1')
}

type NullableAliasedQuery = QueryExecutor | null

export async function nullableAliasedRequiredProperty(client: { query: NullableAliasedQuery }) {
  await client.query('SELECT id FROM nullable_aliased_required_property OFFSET 1')
}

export async function nullableAliasedOptionalProperty(client: { query?: NullableAliasedQuery }) {
  await client.query('SELECT id FROM nullable_aliased_optional_property OFFSET 1')
}

type LoggerOptions = { logger?: (text: string) => void }
type LoggerDependencies = { logger?: (text: string) => void }

export function ordinaryHelperProperties(options: LoggerOptions, deps: LoggerDependencies) {
  const log = options.logger ?? deps.logger
  log('SELECT id FROM ordinary_helper_properties OFFSET 1')
}

export async function unguardedChosenProperty(options?: QueryOptions) {
  const run = options?.query
  await run('SELECT id FROM unguarded_chosen_property OFFSET 1')
}

export function untypedHelperProperties(options, deps) {
  const log = options.logger ?? deps.logger
  log('SELECT id FROM untyped_helper_properties OFFSET 1')
}
