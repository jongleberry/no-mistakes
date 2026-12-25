import { sql } from "@example/db";
import { ACTIVE_LOCKED, MAX_PAGE_SIZE, DAY_MS, STATUSES, LIMITS, Status, ENABLED } from "./constants.mts";
import { DAY_MS as BARREL_DAY_MS } from "./barrel.mts";
import { PAGE_SIZE as PACKAGE_PAGE_SIZE } from "@acme/limits";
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
