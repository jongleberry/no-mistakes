import { sql } from "@example/db";
import { ACTIVE_LOCKED, MAX_PAGE_SIZE, PAGE_SIZE, DAY_MS, STATUSES, LIMITS, TABLES, Status, ENABLED } from "./constants.mts";
import { DAY_MS as BARREL_DAY_MS } from "./barrel.mts";
import { PAGE_SIZE as PACKAGE_PAGE_SIZE } from "@acme/limits";

import type { SQLStatement } from "sql-template-strings";
declare const opaque: { tail(): SQLStatement };
declare function makeTail(): SQLStatement;

// A hole beside an imported constant that the run cannot prove: an opaque
// method call, an opaque call or a calculation over an unannotated parameter.
// Binding any of them could hide a fragment, so the query is unresolved
// although the constant itself is proven. A calculation over a proven scalar,
// like `page * PAGE_SIZE` in byCalculated, still binds.
export function holeOpaqueMethod() {
  return sql`SELECT id FROM members ${opaque.tail()} LIMIT ${PAGE_SIZE}`;
}
export function holeImportedCall() {
  return sql`SELECT id FROM members ${makeTail()} LIMIT ${PAGE_SIZE}`;
}
export function holeUnprovenCalc(offset) {
  return sql`SELECT id FROM members OFFSET ${offset * 2} LIMIT ${PAGE_SIZE}`;
}
export function activeMembers() {
  return sql`SELECT id FROM members WHERE ${ACTIVE_LOCKED}`;
}
export function firstMembers() {
  return sql`SELECT id FROM members LIMIT ${MAX_PAGE_SIZE}`;
}
export function byAge() {
  return sql`SELECT id FROM members WHERE age_ms > ${DAY_MS} FOR UPDATE`;
}
export function quietByAge() {
  return sql`SELECT id FROM members WHERE age_ms > ${DAY_MS}`;
}
export function byStatuses() {
  return sql`SELECT id FROM members WHERE status = ANY(${STATUSES}) FOR UPDATE`;
}
export function quietByStatuses() {
  return sql`SELECT id FROM members WHERE status = ANY(${STATUSES})`;
}
export function byLimit() {
  return sql`SELECT id FROM members LIMIT ${LIMITS.page} FOR UPDATE`;
}
export function quietByLimit() {
  return sql`SELECT id FROM members LIMIT ${LIMITS.page}`;
}
export function byStatus() {
  return sql`SELECT id FROM members WHERE status = ${Status.Active} FOR UPDATE`;
}
export function quietByStatus() {
  return sql`SELECT id FROM members WHERE status = ${Status.Active}`;
}
export function byEnabled() {
  return sql`SELECT id FROM members WHERE enabled = ${ENABLED} FOR UPDATE`;
}
export function quietByEnabled() {
  return sql`SELECT id FROM members WHERE enabled = ${ENABLED}`;
}
export function byBarrelAge() {
  return sql`SELECT id FROM members WHERE age_ms > ${BARREL_DAY_MS} FOR UPDATE`;
}
export function quietByBarrelAge() {
  return sql`SELECT id FROM members WHERE age_ms > ${BARREL_DAY_MS}`;
}
export function byPackageLimit() {
  return sql`SELECT id FROM members LIMIT ${PACKAGE_PAGE_SIZE} FOR UPDATE`;
}
export function quietByPackageLimit() {
  return sql`SELECT id FROM members LIMIT ${PACKAGE_PAGE_SIZE}`;
}
export function byOwner({ id }: { id: string }) {
  return sql`SELECT id FROM members WHERE owner_id = ${id} LIMIT ${MAX_PAGE_SIZE} FOR UPDATE`;
}
export function quietByOwner({ id }: { id: string }) {
  return sql`SELECT id FROM members WHERE owner_id = ${id} LIMIT ${MAX_PAGE_SIZE}`;
}

interface OwnerOptions {
  id: string;
}
// A destructured parameter with a named type binds beside the imported value.
export function byNamedOptions({ id }: OwnerOptions) {
  return sql`SELECT id FROM members WHERE owner_id = ${id} LIMIT ${MAX_PAGE_SIZE} FOR UPDATE`;
}
export function quietByNamedOptions({ id }: OwnerOptions) {
  return sql`SELECT id FROM members WHERE owner_id = ${id} LIMIT ${MAX_PAGE_SIZE}`;
}
// A destructured parameter with an array type binds beside the imported value.
export function byArrayOptions({ ids }: { ids: string[] }) {
  return sql`SELECT id FROM members WHERE owner_id = ANY(${ids}) LIMIT ${MAX_PAGE_SIZE} FOR UPDATE`;
}
export function quietByArrayOptions({ ids }: { ids: string[] }) {
  return sql`SELECT id FROM members WHERE owner_id = ANY(${ids}) LIMIT ${MAX_PAGE_SIZE}`;
}
// A calculated value beside the imported one binds as a value.
export function byCalculated(page: number) {
  return sql`SELECT id FROM members LIMIT ${PAGE_SIZE} OFFSET ${page * PAGE_SIZE} FOR UPDATE`;
}
export function quietByCalculated(page: number) {
  return sql`SELECT id FROM members LIMIT ${PAGE_SIZE} OFFSET ${page * PAGE_SIZE}`;
}
export function byLike(owner: string) {
  return sql`SELECT id FROM members WHERE name LIKE ${`%${owner}%`} LIMIT ${PAGE_SIZE} FOR UPDATE`;
}
export function quietByLike(owner: string) {
  return sql`SELECT id FROM members WHERE name LIKE ${`%${owner}%`} LIMIT ${PAGE_SIZE}`;
}
// A relation name from an imported record stays identifier text.
export function byRelation(id: string) {
  return sql`SELECT id FROM ${TABLES.members} WHERE id = ${id} FOR UPDATE`;
}
export function quietByRelation(id: string) {
  return sql`SELECT id FROM ${TABLES.members} WHERE id = ${id}`;
}
// Spreading an imported object may overwrite what was written before it, so
// the property is not the fragment it looks like — nor is it plain.
export function byOverwrittenSpread() {
  const options = { filter: sql`active FOR UPDATE`, ...LIMITS };
  return sql`SELECT id FROM members WHERE ${options.filter}`;
}
export function quietByOverwrittenSpread() {
  const options = { filter: sql`active`, ...LIMITS };
  return sql`SELECT id FROM members WHERE ${options.filter}`;
}
// A member read on an object spread from an import is not known either way.
export function bySpreadSettings() {
  const settings = { ...LIMITS };
  if (settings.page) {
    return sql`SELECT id FROM members FOR UPDATE`;
  }
  return sql`SELECT id FROM members`;
}
