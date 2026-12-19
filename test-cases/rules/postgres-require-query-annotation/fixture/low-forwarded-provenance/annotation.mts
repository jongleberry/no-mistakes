import sql, { type SQLStatement } from "sql-template-strings";
import { read, write } from "@bench/db";

declare const condition: boolean;
declare const usePrimary: boolean;
declare const filter: unknown;
declare const tail: unknown;
declare const query: unknown;
declare const options: unknown;
declare const key: string;
declare function withPrimaryReads(callback: () => unknown): unknown;

function finishNested(head: SQLStatement) {
  const statement = head.append(" FROM synthetic_table");
  return statement;
}

export function conditionalAppendClosurePositive() {
  const statement = (condition ? sql`/* conditionalAppendA */ SELECT TRUE` : sql`/* conditionalAppendB */ SELECT TRUE`).append(filter).append(sql` FROM synthetic_table`).append(tail);
  const load = () => read(statement);
  return usePrimary ? withPrimaryReads(load) : load();
}

export function conditionalAppendClosureCounterexample() {
  const statement = (condition ? sql`/* conditionalAppendBadA */ SELECT TRUE` : sql`SELECT TRUE`).append(filter).append(sql` FROM synthetic_table`).append(tail);
  const load = () => read(statement);
  return usePrimary ? withPrimaryReads(load) : load();
}

export function nestedConditionalReturnedSelection() {
  const statement = condition
    ? finishNested(sql`/* nestedConditionalA */ SELECT TRUE`)
    : usePrimary
      ? finishNested(sql`/* nestedConditionalB */ SELECT TRUE`)
      : key === "c"
        ? finishNested(sql`/* nestedConditionalC */ SELECT TRUE`)
        : finishNested(sql`/* nestedConditionalD */ SELECT TRUE`);
  return read(statement.text, statement.values, options);
}

export function nestedConditionalReturnedCounterexample() {
  const statement = condition
    ? finishNested(sql`/* nestedConditionalGood */ SELECT TRUE`)
    : finishNested(sql`SELECT TRUE`);
  return read(statement.text, statement.values, options);
}

function buildConditionalA() { return sql`/* conditionalBuilderA */ SELECT TRUE`; }
function buildConditionalB() { return sql`/* conditionalBuilderB */ SELECT TRUE`; }
function buildConditionalC(value: unknown) { return sql`/* conditionalBuilderC */ SELECT TRUE`; }
export function conditionalOverBuilderCalls() {
  const statement = key === "a" ? buildConditionalA() : key === "b" ? buildConditionalB() : buildConditionalC(key);
  return read(statement);
}

export function longAppendWithCallerFragment() {
  let statement = sql`/* longAppend */ SELECT TRUE`;
  if (condition) statement = statement.append(filter);
  statement = statement.append(sql` FROM synthetic_table`).append(tail);
  statement = statement.append(sql` AND TRUE`).append(filter);
  return read(statement);
}

function buildConditionalMissing() { return sql`SELECT TRUE`; }
export function conditionalOverBuilderCallsCounterexample() {
  const statement = key === "a" ? buildConditionalA() : buildConditionalMissing();
  return read(statement);
}

async function forwardPositiveStatement(statement: SQLStatement) {
  await write(statement, { query });
}
forwardPositiveStatement(sql`/* forwardedPositive */ SELECT TRUE`);
forwardPositiveStatement(sql`/* forwardedPositiveAgain */ SELECT TRUE`);
async function forwardMixedStatement(statement: SQLStatement) {
  await write(statement, { query });
}
forwardMixedStatement(sql`/* forwardedMixedGood */ SELECT TRUE`);
forwardMixedStatement(sql`SELECT TRUE`);

async function forwardAdditionalStatement(statement: SQLStatement) {
  await write(statement, { query });
}
forwardAdditionalStatement(sql`/* forwardedAdditional */ SELECT TRUE`);

function forwardExtra(tx, statement) { return tx(statement); }
forwardExtra(read, sql`/* forwardedExtraRejectedShape */ SELECT TRUE`, "extra");

function forwardSpread(tx, statement) { return tx(statement); }
forwardSpread(read, sql`/* forwardedSpreadRejectedShape */ SELECT TRUE`, ...[]);

declare const extra: unknown[];
function prefix(tx, statement) { return tx(statement); }
prefix(...[read, "SELECT 1", ...extra]);
prefix(...[read, "SELECT 2", ...[...extra]]);
prefix(...[read, ...extra, "SELECT 3"]);
prefix(...[read, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]);
prefix(...[read, ...[...[...[...[...[...[...[...[...[...[...[...[...[...[...[...[...[0]]]]]]]]]]]]]]]]]]);
prefix(...[...extra, read, "SELECT 4"]);
prefix(...[...extra], read, "SELECT 5");
prefix(...[read, ...[0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0, 0]]);
prefix(...[], read, "SELECT 6");
