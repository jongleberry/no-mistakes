import sql from "sql-template-strings";
import { read } from "@example/db";
import { exportedAuditDigest, exportedDigest } from "./helpers";

declare function missingHelper(alias: string): string;

function digestExpr(alias: "art") {
  return `encode(${alias}.body_hash, 'hex')`;
}

function auditDigestExpr(alias: "art", audit: "aud") {
  return `${digestExpr(alias)} ||
    CASE WHEN ${audit}.state = 'hold' THEN ':held' ELSE '' END`;
}

// Nested call to a multi-line template helper (inner template contains a newline).
function wrappedAuditDigest(alias: "art", audit: "aud") {
  return `COALESCE(${auditDigestExpr(alias, audit)}, '')`;
}

// Same-file template helper interpolating an imported template helper.
function localCallingImported(alias: "art", audit: "aud") {
  return `${exportedDigest(alias)} ||
    CASE WHEN ${audit}.state = 'hold' THEN ':held' ELSE '' END`;
}

// Multi-line inner template helper called by an outer template helper.
function multilineDigest(alias: "art") {
  return `encode(
    ${alias}.body_hash,
    'hex'
  )`;
}

function outerOfMultiline(alias: "art", audit: "aud") {
  return `${multilineDigest(alias)} || ${audit}.state`;
}

// 0-arg helper calling nested template helper.
function buildAuditQuery() {
  return sql`SELECT `
    .append(auditDigestExpr("art", "aud"))
    .append(sql` FROM articles art, audits aud`);
}

// Forward reference, 3-level nesting, reordered/repeated params, and mixed literal arg.
function outerFilter(first: string, second: string) {
  return `${middleFilter(second, first)} AND ${first}.active`;
}

function middleFilter(a: string, b: string) {
  return `${leafCol(b, "code")} = ${a}.ref`;
}

function leafCol(alias: string, col: string) {
  return `${alias}.${col}`;
}

function lockClause(mode: string) {
  return `FOR ${mode}`;
}

function lockedTable(table: string) {
  return `id FROM ${table} FOR UPDATE`;
}

// `$` immediately before `${...}` must never drop a nested lock clause.
function dollarInnerLock(table: string) {
  return `SELECT $${lockedTable(table)}`;
}

function dollarParamBeforeLock(table: string, n: string, mode: string) {
  return `SELECT id FROM ${table} WHERE id = $${n} ${lockClause(mode)}`;
}

function tableLock(table: string, mode: string) {
  return `SELECT id FROM ${table} ${lockClause(mode)}`;
}

function selectClause(col: string) {
  return `SELECT ${col}`;
}

function tableRead(table: string, col: string) {
  return `${selectClause(col)} FROM ${table}`;
}

// Unreadable helpers: must remain unanalyzed, never silent.
function withUnknown(alias: string) {
  return `${missingHelper(alias)} || 'x'`;
}

function withDynamicArg(alias: string) {
  return `${digestExpr(alias.trim() as "art")}`;
}

function cycleA(alias: string): string {
  return `${cycleB(alias)}`;
}

function cycleB(alias: string): string {
  return `${cycleA(alias)}`;
}

function selfCycle(alias: string): string {
  return `${selfCycle(alias)}`;
}

function shadowed(digestExpr: (alias: string) => string) {
  return `${digestExpr("art")}`;
}

function missingArg() {
  return `${(digestExpr as () => string)()}`;
}

function optionalInner(alias: string) {
  return `${(digestExpr as ((a: string) => string) | undefined)?.(alias)}`;
}

function newlineLiteral(alias: string) {
  return `${leafCol(alias, "a\nb")}`;
}

export async function runCleanTwins() {
  await read(
    sql`SELECT `
      .append(auditDigestExpr("art", "aud"))
      .append(sql` FROM articles art, audits aud`),
  );
  await read(
    sql`SELECT id FROM articles art, audits aud WHERE `.append(
      outerFilter("art", "aud"),
    ),
  );
  await read(tableRead("articles", "id"));
  await read(
    sql`SELECT `
      .append(exportedAuditDigest("art", "aud"))
      .append(sql` FROM articles art, audits aud`),
  );
  await read(
    sql`SELECT `
      .append(wrappedAuditDigest("art", "aud"))
      .append(sql` FROM articles art, audits aud`),
  );
  await read(
    sql`SELECT `
      .append(localCallingImported("art", "aud"))
      .append(sql` FROM articles art, audits aud`),
  );
  await read(
    sql`SELECT `
      .append(outerOfMultiline("art", "aud"))
      .append(sql` FROM articles art, audits aud`),
  );
  await read(buildAuditQuery());
  await read(
    `SELECT ${auditDigestExpr("art", "aud")} FROM articles art, audits aud`,
  );
  const query = sql`SELECT `;
  query.append(auditDigestExpr("art", "aud"));
  query.append(sql` FROM articles art, audits aud`);
  await read(query);
}

export async function runLockTwins() {
  await read(
    sql`SELECT `
      .append(auditDigestExpr("art", "aud"))
      .append(sql` FROM articles art, audits aud FOR UPDATE`),
  );
  await read(
    sql`SELECT id FROM articles art, audits aud WHERE `
      .append(outerFilter("art", "aud"))
      .append(sql` FOR SHARE`),
  );
  await read(tableLock("articles", "UPDATE"));
  await read(
    sql`SELECT `
      .append(exportedAuditDigest("art", "aud"))
      .append(sql` FROM articles art, audits aud FOR NO KEY UPDATE`),
  );
  await read(
    sql`SELECT `
      .append(wrappedAuditDigest("art", "aud"))
      .append(sql` FROM articles art, audits aud FOR UPDATE`),
  );
  await read(
    sql`SELECT `
      .append(outerOfMultiline("art", "aud"))
      .append(sql` FROM articles art, audits aud FOR SHARE`),
  );
}

export async function runUnreadableTwins() {
  await read(
    sql`SELECT `.append(withUnknown("art")).append(sql` FROM articles art`),
  );
  await read(
    sql`SELECT `.append(withDynamicArg("art")).append(sql` FROM articles art`),
  );
  await read(
    sql`SELECT `.append(cycleA("art")).append(sql` FROM articles art`),
  );
  await read(
    sql`SELECT `.append(selfCycle("art")).append(sql` FROM articles art`),
  );
  await read(
    sql`SELECT `.append(shadowed(digestExpr)).append(sql` FROM articles art`),
  );
  await read(
    sql`SELECT `.append(missingArg()).append(sql` FROM articles art`),
  );
  await read(
    sql`SELECT `.append(optionalInner("art")).append(sql` FROM articles art`),
  );
  await read(
    sql`SELECT `.append(newlineLiteral("art")).append(sql` FROM articles art`),
  );
}

export async function runDollarPrefixForms() {
  await read(dollarInnerLock("articles"));
  await read(dollarParamBeforeLock("articles", "1", "UPDATE"));
}
