import { Sloppy } from '@workspace/db'
import type {
  Base, Boxed, Both, Bare, Derived, Factory, Holder, Mixed, Nope, Pair, Prop, Split, Twice,
} from '@workspace/db'
export async function viaBase(derived: Derived) {
  const client = await derived.connect()
  await client.query('TRUNCATE declared_extends')
}
export async function viaIntersection(both: Both) {
  const client = await both.connect()
  await client.query('TRUNCATE declared_intersection')
}
export async function viaClassProperty(holder: Holder) { await holder.client.query('TRUNCATE declared_class_property') }
export async function poisoned(mixed: Mixed) {
  const client = await mixed.connect()
  await client.query('TRUNCATE declared_any_member')
}
export async function notMethod(prop: Prop) {
  const client = await prop.connect()
  await client.query('TRUNCATE declared_property_not_method')
}
export async function noMethod(bare: Bare) {
  const client = await bare.connect()
  await client.query('TRUNCATE declared_missing_method')
}
export async function anyBase(opaque: any) {
  const client = await opaque.connect()
  await client.query('TRUNCATE declared_any_base')
}
export async function eitherBase(either: Base | Derived) {
  const client = await either.connect()
  await client.query('TRUNCATE declared_union_base')
}
export async function undeclaredReturn() {
  const client = await new Sloppy().open()
  await client.query('TRUNCATE declared_undeclared_return')
}
export async function missingExport(nope: Nope) { await nope.client.query('TRUNCATE declared_missing_export') }
export async function pairs(pair: Pair) { await pair.first.query('TRUNCATE declared_bad_promise') }
export async function unusedBase(base: Base) { return base }
export async function aliasedAny(boxed: Boxed) { await boxed.client.query('TRUNCATE declared_aliased_any') }
export async function mergedOverloads(split: Split) {
  const client = await split.connect()
  await client.query('TRUNCATE declared_merged_overloads')
}
export async function memberOverloads(twice: Twice) {
  const client = await twice.connect()
  await client.query('TRUNCATE declared_member_overloads')
}
export function genericMethod(factory: Factory) {
  const client = factory.make()
  client.query('TRUNCATE declared_generic_method')
}
import type { Callable, Outer } from '@workspace/db'
export function callable(c: Callable) { c.client.query('TRUNCATE callable_client') }
export async function loose(outer: Outer) {
  outer.client.query('TRUNCATE loose_client')
  const client = await outer.connect()
  client.query('TRUNCATE loose_method')
}
