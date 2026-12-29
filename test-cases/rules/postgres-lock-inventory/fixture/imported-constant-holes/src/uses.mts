import { query, sql } from "@example/db";
import { ACTIVE_LOCKED, MAX_PAGE_SIZE, PAGE_SIZE, PLAIN_TEXT, DAY_MS, STATUSES, LIMITS, Status, ENABLED, threshold, NEGATIVE_OFFSET, MEMBERS_TABLE, ID_COLUMN } from "./constants.mts";
import { DAY_MS as BARREL_DAY_MS } from "./barrel.mts";
import * as limits from "./constants.mts";
import { PAGE_SIZE as PACKAGE_PAGE_SIZE } from "@acme/limits";
import { activeMembers, firstMembers, byAge, quietByAge, byStatuses, quietByStatuses, byLimit, quietByLimit, byStatus, quietByStatus, byEnabled, quietByEnabled, byBarrelAge, quietByBarrelAge, byPackageLimit, quietByPackageLimit, byOwner, quietByOwner, byNamedOptions, quietByNamedOptions, byArrayOptions, quietByArrayOptions, byCalculated, quietByCalculated, byLike, quietByLike, byRelation, quietByRelation, holeOpaqueMethod, holeImportedCall, holeUnprovenCalc, byOverwrittenSpread, quietByOverwrittenSpread, bySpreadSettings } from "./helpers.mts";

// A helper reads a complete exported fragment constant in its own template;
// an executor hole keeps the same import unresolved rather than binding it.
export async function constants() {
  await query(activeMembers()); // LOCK
  await query(sql`SELECT id FROM members WHERE ${ACTIVE_LOCKED}`); // GAP
  await query(sql`SELECT id FROM members WHERE name = ${PLAIN_TEXT}`); // CLEAN
  await query(sql`SELECT id FROM members LIMIT ${MAX_PAGE_SIZE}`); // CLEAN
}

// A hole naming a bound imported constant stays read: calculations, arrays,
// objects of plain values, enum members, booleans, a `let`, a negative
// number, a barrel re-export and a name from a package are all bound values.
export async function boundConstants() {
  await query(sql`SELECT id FROM members WHERE age_ms > ${DAY_MS}`); // CLEAN
  await query(sql`SELECT id FROM members WHERE status = ANY(${STATUSES})`); // CLEAN
  await query(sql`SELECT id FROM members LIMIT ${LIMITS.page}`); // CLEAN
  await query(sql`SELECT id FROM members WHERE status = ${Status.Active}`); // CLEAN
  await query(sql`SELECT id FROM members WHERE enabled = ${ENABLED}`); // CLEAN
  await query(sql`SELECT id FROM members WHERE score > ${threshold}`); // CLEAN
  await query(sql`SELECT id FROM members WHERE age_ms > ${BARREL_DAY_MS}`); // CLEAN
  await query(sql`SELECT id FROM members LIMIT ${PACKAGE_PAGE_SIZE}`); // CLEAN
  await query(sql`SELECT id FROM members WHERE score > ${NEGATIVE_OFFSET}`); // CLEAN
  await query(sql`SELECT id FROM members LIMIT ${LIMITS.missing}`); // CLEAN
  await query(firstMembers()); // CLEAN
}

// Ordinary imported values stay read in a loop, from a module constant, through
// a namespace import and through a computed key. The twin without `FOR UPDATE`
// is quiet beside each one.
export async function ordinaryValues(ids: number[]) {
  for (const id of ids) {
    await query(sql`SELECT id FROM members WHERE id = ${id} LIMIT ${PAGE_SIZE} FOR UPDATE`); // LOCK
    await query(sql`SELECT id FROM members WHERE id = ${id} LIMIT ${PAGE_SIZE}`); // CLEAN
  }
}

const LIST = sql`SELECT id FROM members LIMIT ${MAX_PAGE_SIZE} FOR UPDATE`; // LOCK
const LIST_QUIET = sql`SELECT id FROM members LIMIT ${MAX_PAGE_SIZE}`;

export async function moduleConstant() {
  await query(LIST);
  await query(LIST_QUIET);
  await query(sql`SELECT id FROM members LIMIT ${limits.PAGE_SIZE} FOR UPDATE`); // LOCK
  await query(sql`SELECT id FROM members LIMIT ${limits.PAGE_SIZE}`); // CLEAN
  await query(sql`SELECT id FROM members LIMIT ${limits["PAGE_SIZE"]} FOR UPDATE`); // LOCK
  await query(sql`SELECT id FROM members LIMIT ${limits["PAGE_SIZE"]}`); // CLEAN
  await query(sql`SELECT id FROM members LIMIT ${LIMITS["per-run"]} FOR UPDATE`); // LOCK
  await query(sql`SELECT id FROM members LIMIT ${LIMITS["per-run"]}`); // CLEAN
}

// Imported helpers bind ordinary imported values in their own templates. Each
// locked form sits beside the same query without the lock.
export async function helperConstants(id: string) {
  await query(byAge()); // LOCK
  await query(quietByAge());
  await query(byStatuses()); // LOCK
  await query(quietByStatuses());
  await query(byLimit()); // LOCK
  await query(quietByLimit());
  await query(byStatus()); // LOCK
  await query(quietByStatus());
  await query(byEnabled()); // LOCK
  await query(quietByEnabled());
  await query(byBarrelAge()); // LOCK
  await query(quietByBarrelAge());
  await query(byPackageLimit()); // LOCK
  await query(quietByPackageLimit());
  await query(byOwner({ id })); // LOCK
  await query(quietByOwner({ id }));
}

function sameFileByAge() {
  return sql`SELECT id FROM members WHERE age_ms > ${DAY_MS} FOR UPDATE`; // LOCK
}
function quietSameFileByAge() {
  return sql`SELECT id FROM members WHERE age_ms > ${DAY_MS}`;
}

// The same helper shape in the executor's own module uses the same imported
// constant decision.
export async function sameFileHelperConstants() {
  await query(sameFileByAge());
  await query(quietSameFileByAge());
}

// A chain in a loop binds the imported value in its base template, then reads
// the appended lock. The twin appends text without one.
export async function chainedConstants(ids: number[]) {
  for (const id of ids) {
    await query(sql`SELECT id FROM members WHERE id = ${id} LIMIT ${PAGE_SIZE}`.append(sql` FOR UPDATE`)); // LOCK
    await query(sql`SELECT id FROM members WHERE id = ${id} LIMIT ${PAGE_SIZE}`.append(sql` OFFSET 0`));
  }
}

// Helper forms beside their twins without the lock: a destructured parameter
// of a named or array type, a calculated value, a template-string value and a
// relation name, all beside an imported constant.
export async function blockingHelperForms(page: number, ids: string[]) {
  await query(byNamedOptions({ id: "a" })); // LOCK
  await query(quietByNamedOptions({ id: "a" }));
  await query(byArrayOptions({ ids })); // LOCK
  await query(quietByArrayOptions({ ids }));
  await query(byCalculated(page)); // LOCK
  await query(quietByCalculated(page));
  await query(byLike("a")); // LOCK
  await query(quietByLike("a"));
  await query(byRelation("a")); // LOCK
  await query(quietByRelation("a"));
}

// A builder whose base text binds an imported constant, an append under an
// if, the lock in a final append, and the query of the variable. The twin
// ends without the lock.
export async function blockingConditionalAppend(owner: string) {
  const statement = sql`SELECT id FROM members WHERE age_ms > ${DAY_MS}`;
  if (owner) statement.append(sql` AND owner_id = ${owner}`);
  statement.append(sql` FOR UPDATE`); // LOCK
  await query(statement);
}
export async function quietConditionalAppend(owner: string) {
  const statement = sql`SELECT id FROM members WHERE age_ms > ${DAY_MS}`;
  if (owner) statement.append(sql` AND owner_id = ${owner}`);
  statement.append(sql` OFFSET 0`);
  await query(statement);
}

// An imported identifier in a non-value position — after `schema.` or in a
// column position — keeps identifier text instead of a bind, so valid SQL
// still parses and the lock is read. Each beside its twin without one.
export async function blockingSchemaRelation(owner: string) {
  await query(sql`SELECT id FROM public.${MEMBERS_TABLE} WHERE owner_id = ${owner} FOR UPDATE`); // LOCK
  await query(sql`SELECT id FROM public.${MEMBERS_TABLE} WHERE owner_id = ${owner} OFFSET 0`);
}
export async function blockingSetColumn(owner: string) {
  await query(sql`UPDATE members SET ${ID_COLUMN} = 1 WHERE owner_id = ${owner}; SELECT id FROM members FOR UPDATE`); // LOCK
  await query(sql`UPDATE members SET ${ID_COLUMN} = 1 WHERE owner_id = ${owner}; SELECT id FROM members OFFSET 0`);
}
export async function blockingInsertColumns(owner: string) {
  await query(sql`INSERT INTO members (${ID_COLUMN}) SELECT id FROM owners WHERE owner_id = ${owner} FOR UPDATE`); // LOCK
  await query(sql`INSERT INTO members (${ID_COLUMN}) SELECT id FROM owners WHERE owner_id = ${owner}`);
}
export async function blockingQualifiedInsertColumns(owner: string) {
  await query(sql`INSERT INTO public.members (${ID_COLUMN}) SELECT id FROM owners WHERE owner_id = ${owner} FOR UPDATE`); // LOCK
  await query(sql`INSERT INTO public.members (${ID_COLUMN}) SELECT id FROM owners WHERE owner_id = ${owner}`);
}
export async function blockingConflictTarget(owner: string) {
  await query(sql`INSERT INTO members (id) VALUES (1) ON CONFLICT (${ID_COLUMN}) DO NOTHING; SELECT id FROM members WHERE owner_id = ${owner} FOR UPDATE`); // LOCK
  await query(sql`INSERT INTO members (id) VALUES (1) ON CONFLICT (${ID_COLUMN}) DO NOTHING; SELECT id FROM members WHERE owner_id = ${owner} OFFSET 0`);
}
export async function blockingUsingList(owner: string) {
  await query(sql`SELECT id FROM members JOIN owners USING (${ID_COLUMN}) WHERE owner_id = ${owner} FOR UPDATE`); // LOCK
  await query(sql`SELECT id FROM members JOIN owners USING (${ID_COLUMN}) WHERE owner_id = ${owner} OFFSET 0`);
}

// The matrix of unprovable hole forms beside an imported constant: every one
// is unresolved, since a fragment the hole hides would vanish if it bound.
export async function unprovableHoles() {
  await query(holeOpaqueMethod()); // GAP
  await query(holeImportedCall()); // GAP
  await query(holeUnprovenCalc(2)); // GAP
}

// Spreading an imported object in a helper makes what it holds unknown: the
// fragment it may overwrite is neither read nor bound away, and a lock behind
// a member test is no longer missed.
export async function spreadImportedObjects() {
  await query(byOverwrittenSpread()); // GAP
  await query(quietByOverwrittenSpread()); // GAP
  await query(bySpreadSettings()); // LOCK
}

export async function objectQuery() {
  const statement = sql`SELECT id FROM members WHERE age_ms > ${DAY_MS}`;
  await query({ text: statement }); // GAP
}
