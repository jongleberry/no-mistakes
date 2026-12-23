import { sql } from "@example/db";

// Each function appends to its builder inside one expression form.
function keep(value: unknown) {
  return value;
}

export function templateHole() {
  const q = sql`SELECT 1`;
  const v = `${q.append(sql` AND appended`)}`;
  return q;
}
export function trustedTagHole() {
  const q = sql`SELECT 1`;
  const v = sql`x ${q.append(sql` AND appended`)}`;
  return q;
}
export function otherTagHole() {
  const q = sql`SELECT 1`;
  const v = other`x ${q.append(sql` AND appended`)}`;
  return q;
}
export function rawTagHole() {
  const q = sql`SELECT 1`;
  const v = String.raw`x ${q.append(sql` AND appended`)}`;
  return q;
}
export function arrayElement() {
  const q = sql`SELECT 1`;
  const v = [q.append(sql` AND appended`)];
  return q;
}
export function arraySpread() {
  const q = sql`SELECT 1`;
  const v = [...q.append(sql` AND appended`)];
  return q;
}
export function objectValue() {
  const q = sql`SELECT 1`;
  const v = { key: q.append(sql` AND appended`) };
  return q;
}
export function objectTextValue() {
  const q = sql`SELECT 1`;
  const v = { text: q.append(sql` AND appended`) };
  return q;
}
export function objectComputedKey() {
  const q = sql`SELECT 1`;
  const v = { [q.append(sql` AND appended`)]: 1 };
  return q;
}
export function objectSpread() {
  const q = sql`SELECT 1`;
  const v = { ...q.append(sql` AND appended`) };
  return q;
}
export function arrowCalled() {
  const q = sql`SELECT 1`;
  const v = (() => q.append(sql` AND appended`))();
  return q;
}
export function functionCalled() {
  const q = sql`SELECT 1`;
  const v = (function () { return q.append(sql` AND appended`); })();
  return q;
}
export function classStaticBlock() {
  const q = sql`SELECT 1`;
  const v = class { static { q.append(sql` AND appended`); } };
  return q;
}
export function classComputedKey() {
  const q = sql`SELECT 1`;
  const v = class { [q.append(sql` AND appended`)] = 1 };
  return q;
}
export function classHeritage() {
  const q = sql`SELECT 1`;
  const v = class extends q.append(sql` AND appended`) {};
  return q;
}
export function assignment() {
  const q = sql`SELECT 1`;
  let v; v = q.append(sql` AND appended`);
  return q;
}
export function assignmentOperator() {
  const q = sql`SELECT 1`;
  let v; v ??= q.append(sql` AND appended`);
  return q;
}
export function assignmentTarget() {
  const q = sql`SELECT 1`;
  const v = {}; v[q.append(sql` AND appended`)] = 1;
  return q;
}
export function additionLeft() {
  const q = sql`SELECT 1`;
  const v = q.append(sql` AND appended`) + 'x';
  return q;
}
export function additionRight() {
  const q = sql`SELECT 1`;
  const v = 'x' + q.append(sql` AND appended`);
  return q;
}
export function strictEquality() {
  const q = sql`SELECT 1`;
  const v = q.append(sql` AND appended`) === 'x';
  return q;
}
export function looseInequality() {
  const q = sql`SELECT 1`;
  const v = 'x' != q.append(sql` AND appended`);
  return q;
}
export function relational() {
  const q = sql`SELECT 1`;
  const v = q.append(sql` AND appended`) < 1;
  return q;
}
export function instanceOf() {
  const q = sql`SELECT 1`;
  const v = q.append(sql` AND appended`) instanceof Object;
  return q;
}
export function inOperator() {
  const q = sql`SELECT 1`;
  const v = 'text' in q.append(sql` AND appended`);
  return q;
}
export function not() {
  const q = sql`SELECT 1`;
  const v = !q.append(sql` AND appended`);
  return q;
}
export function negation() {
  const q = sql`SELECT 1`;
  const v = -q.append(sql` AND appended`);
  return q;
}
export function typeOf() {
  const q = sql`SELECT 1`;
  const v = typeof q.append(sql` AND appended`);
  return q;
}
export function voidOperator() {
  const q = sql`SELECT 1`;
  const v = void q.append(sql` AND appended`);
  return q;
}
export function deleteOperator() {
  const q = sql`SELECT 1`;
  delete q.append(sql` AND appended`).text;
  return q;
}
export function update() {
  const q = sql`SELECT 1`;
  q.append(sql` AND appended`).count++;
  return q;
}
export function conditionalTest() {
  const q = sql`SELECT 1`;
  const v = q.append(sql` AND appended`) ? 1 : 2;
  return q;
}
export function conditionalConsequent() {
  const q = sql`SELECT 1`;
  const v = true ? q.append(sql` AND appended`) : null;
  return q;
}
export function conditionalAlternate() {
  const q = sql`SELECT 1`;
  const v = false ? null : q.append(sql` AND appended`);
  return q;
}
export function andLeft() {
  const q = sql`SELECT 1`;
  const v = q.append(sql` AND appended`) && 1;
  return q;
}
export function andRight() {
  const q = sql`SELECT 1`;
  const v = true && q.append(sql` AND appended`);
  return q;
}
export function orRight() {
  const q = sql`SELECT 1`;
  const v = false || q.append(sql` AND appended`);
  return q;
}
export function nullishRight() {
  const q = sql`SELECT 1`;
  const v = null ?? q.append(sql` AND appended`);
  return q;
}
export function sequence() {
  const q = sql`SELECT 1`;
  const v = (q.append(sql` AND appended`), 1);
  return q;
}
export function parenthesized() {
  const q = sql`SELECT 1`;
  const v = (q.append(sql` AND appended`));
  return q;
}
export function callArgument() {
  const q = sql`SELECT 1`;
  const v = keep(q.append(sql` AND appended`));
  return q;
}
export function ignoredCallArgument() {
  const q = sql`SELECT 1`;
  unknown(q.append(sql` AND appended`));
  return q;
}
export function ignoredCallArray() {
  const q = sql`SELECT 1`;
  unknown([q.append(sql` AND appended`)]);
  return q;
}
export function callSpreadArgument() {
  const q = sql`SELECT 1`;
  unknown(...q.append(sql` AND appended`));
  return q;
}
export function callMemberArgument() {
  const q = sql`SELECT 1`;
  logger.info(q.append(sql` AND appended`));
  return q;
}
export function callee() {
  const q = sql`SELECT 1`;
  q.append(sql` AND appended`).toString();
  return q;
}
export function calleeOfCall() {
  const q = sql`SELECT 1`;
  keep(1)(q.append(sql` AND appended`));
  return q;
}
export function optionalCall() {
  const q = sql`SELECT 1`;
  unknown?.(q.append(sql` AND appended`));
  return q;
}
export function optionalMemberCall() {
  const q = sql`SELECT 1`;
  logger?.info(q.append(sql` AND appended`));
  return q;
}
export function newArgument() {
  const q = sql`SELECT 1`;
  const v = new Box(q.append(sql` AND appended`));
  return q;
}
export function staticMemberObject() {
  const q = sql`SELECT 1`;
  const v = q.append(sql` AND appended`).text;
  return q;
}
export function computedMemberObject() {
  const q = sql`SELECT 1`;
  const v = q.append(sql` AND appended`)['text'];
  return q;
}
export function computedMemberKey() {
  const q = sql`SELECT 1`;
  const v = logger[q.append(sql` AND appended`)];
  return q;
}
export function optionalMemberObject() {
  const q = sql`SELECT 1`;
  const v = q.append(sql` AND appended`)?.text;
  return q;
}
export function importArgument() {
  const q = sql`SELECT 1`;
  const v = import(q.append(sql` AND appended`));
  return q;
}
export function asExpression() {
  const q = sql`SELECT 1`;
  const v = q.append(sql` AND appended`) as unknown;
  return q;
}
export function satisfiesExpression() {
  const q = sql`SELECT 1`;
  const v = q.append(sql` AND appended`) satisfies unknown;
  return q;
}
export function nonNull() {
  const q = sql`SELECT 1`;
  const v = q.append(sql` AND appended`)!;
  return q;
}
export function angleAssertion() {
  const q = sql`SELECT 1`;
  const v = <unknown>q.append(sql` AND appended`);
  return q;
}
export function instantiation() {
  const q = sql`SELECT 1`;
  const v = keep<string>(q.append(sql` AND appended`));
  return q;
}
export function joinReceiver() {
  const q = sql`SELECT 1`;
  const v = [q.append(sql` AND appended`)].join(', ');
  return q;
}
export function joinSeparator() {
  const q = sql`SELECT 1`;
  const v = ['a'].join(q.append(sql` AND appended`));
  return q;
}
export function joinText() {
  const q = sql`SELECT 1`;
  const v = { text: [q.append(sql` AND appended`)].join(', ') };
  return q;
}
export function appendArgument() {
  const q = sql`SELECT 1`;
  const other = sql`x`; other.append(q.append(sql` AND appended`));
  return q;
}
export function appendReceiver() {
  const q = sql`SELECT 1`;
  q.append(sql` AND appended`).append(sql` AND more`);
  return q;
}
export async function awaited() {
  const q = sql`SELECT 1`;
  await q.append(sql` AND appended`);
  return q;
}
export function* yielded() {
  const q = sql`SELECT 1`;
  yield q.append(sql` AND appended`);
  return q;
}
