import sql, { type SQLStatement } from "sql-template-strings";

export interface Tail {
  tail: SQLStatement;
}

// Helpers that change the statement they are given.
export function addLock({ tail }: Tail) {
  tail.append(sql` FOR UPDATE`);
}
export function addLockText({ tail }: Tail) {
  tail.append(" FOR UPDATE");
}
export function addLockWhole(args: Tail) {
  args.tail.append(sql` FOR UPDATE`);
}
export function relayLock({ tail }: Tail) {
  addLock({ tail });
}
export function relayLockWhole(args: Tail) {
  addLock(args);
}
export function addLockRest({ ...others }: Tail) {
  others.tail.append(sql` FOR UPDATE`);
}
export function addLockNested({ by: { tail } }: { by: Tail }) {
  tail.append(sql` FOR UPDATE`);
}
const key = "tail";
export function addLockComputed({ [key]: tail }: Tail) {
  tail.append(sql` FOR UPDATE`);
}
export function addLockLater({ tail }: Tail) {
  const statements = [tail];
  statements.forEach((statement) => statement.append(sql` FOR UPDATE`));
}

// Helpers without SQL. The whole body can be read, and none of it can change a
// statement.
export function checkLabel({ label }: { label: string }) {
  if (!label) throw new Error("label is required");
}
export function checkKind({ kind, label = "none" }: { kind: string; label?: string; tail?: unknown }) {
  const active = "active";
  if (kind !== active && !label) return false;
  return true;
}

// This one has no SQL either, but what `print` does with the value is not known.
declare const format: { print(details: unknown): void };
export function printTail({ tail }: Tail) {
  format.print(tail);
}

export const BY_NAME = sql`name`;
