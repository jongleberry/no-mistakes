import sql, { type SQLStatement } from "sql-template-strings";

declare function other(details: unknown): void;
declare const log: { print(text: unknown): void };
const key = "tail";
const names = ["a", "b"];

// Bodies that are known in full and cannot change SQL.
export function silentEmpty() {}
export function silentCheck({ id }: { id: string }) {
  if (!id) throw new Error("id is required");
}
export function silentReads({ id, tail = null }: { id: string; tail?: SQLStatement | null }) {
  const label = `id ${id}`;
  const known = { label, ids: [id, 1, true, undefined], ...names };
  if (tail && known.label === label) return known;
  return id ? tail : (id ?? label + "x") || !id;
}
export function silentLoop({ ids }: { ids: string[] }) {
  for (const id of ids) {
    if (id === "") return false;
  }
  return true;
}
export function silentSwitch({ kind }: { kind: string }) {
  switch (kind) {
    case "a":
      return "first";
    default:
      throw new Error("unknown kind");
  }
}
export function silentPrints({ tail }: { tail: SQLStatement }) {
  console.log("tail", tail, { text: tail.text });
}
export const silentArrow = ({ id }: { id: string }) => id === "a";

// Bodies that write SQL, or that may.
export function writesAppend({ tail }: { tail: SQLStatement }) {
  tail.append(sql` FOR UPDATE`);
}
export function writesText({ tail }: { tail: SQLStatement }) {
  tail.append(" FOR UPDATE");
}
export function writesTag({ tail }: { tail: SQLStatement }) {
  const copied = sql`SELECT 1 ${tail}`;
  return copied === tail;
}
export function writesInPrint({ tail }: { tail: SQLStatement }) {
  console.log(tail.append(" FOR UPDATE"));
}
export function writesByShadow({ tail, console }: { tail: SQLStatement; console: { log(value: unknown): void } }) {
  console.log(tail);
}
export function writesInProperty({ tail }: { tail: SQLStatement }) {
  return { size: [tail.append(" FOR UPDATE")] };
}
export function writesInTest({ tail }: { tail: SQLStatement }) {
  if (tail.append(" FOR UPDATE")) return 1;
}
export function writesInHole({ tail }: { tail: SQLStatement }) {
  return `${tail.append(" FOR UPDATE")}`;
}
export function writesInLoop({ tail }: { tail: SQLStatement }) {
  for (const name of names) tail.append(name);
}
export function writesInDefault({ tail, size = tail.append(" FOR UPDATE") }: { tail: SQLStatement; size?: unknown }) {
  return size;
}
export function writesAsDefault(tail: SQLStatement, size = tail.append(" FOR UPDATE")) {
  return size;
}
export function writesBeforeJoin({ tail }: { tail: SQLStatement }) {
  return [tail.append(" FOR UPDATE")].join(",");
}
export function writesThroughCall({ tail }: { tail: SQLStatement }) {
  other({ tail });
}
export function writesThroughMember({ tail }: { tail: SQLStatement }) {
  log.print(tail);
}
export function writesByAssignment({ tail }: { tail: SQLStatement }) {
  tail.text = "SELECT 1 FOR UPDATE";
}
export function writesNested({ tail }: { tail: SQLStatement }) {
  function change() {
    tail.append(" FOR UPDATE");
  }
  return change;
}
export function writesRest({ ...others }: { tail: SQLStatement }) {
  others.tail.append(" FOR UPDATE");
}
export function writesComputed({ [key]: tail }: { tail: SQLStatement }) {
  tail.append(" FOR UPDATE");
}
