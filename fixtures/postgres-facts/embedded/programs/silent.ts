import sql, { type SQLStatement } from "sql-template-strings";

declare function other(details: unknown): void;
declare const log: { print(...values: unknown[]): void; child: { print(text: unknown): void } };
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
export function silentUnionText({ tail }: { tail: SQLStatement | null }) {
  if (tail) log.print(tail.text);
}
export function silentLogsText({ tail }: { tail: SQLStatement }) {
  log.print(tail.text, tail.values, [tail.values.length], { text: tail.text });
  log.child.print(`tail ${tail.text}` + tail);
}
export function silentLogsScalars(label: string, size: number | undefined, tail: SQLStatement) {
  log.print(label, size, label === "a" ? "first" : label, JSON.stringify(tail.values), !tail);
}
export const silentArrow = ({ id }: { id: string }) => id === "a";
export function silentTextChain(tail: SQLStatement) {
  log.print(tail.text.replace(/\s+/g, " ").trim().slice(0, 200));
}
export function silentStartsWithGuard(tail: SQLStatement) {
  if (!tail.text.startsWith("SELECT")) throw new Error("unexpected");
}
export function silentLocalText(tail: SQLStatement) {
  const text = tail.text;
  log.print(text.slice(0, 200));
}
export function silentDestructure(tail: SQLStatement) {
  const { text, values } = tail;
  log.print(text, values);
}
export async function silentAsyncMetrics(tail: SQLStatement) {
  await log.print(tail.text);
}
export function silentTryCatch(tail: SQLStatement) {
  try {
    log.print(tail.text);
  } catch (err) {
    log.print(err);
  }
}
export function silentValuesMap(tail: SQLStatement) {
  log.print(tail.text, tail.values.map((v) => typeof v));
}
export function silentValuesJoin(tail: SQLStatement) {
  log.print(tail.values.join(", "));
}
export function silentValuesIndex(tail: SQLStatement) {
  log.print(tail.values[0]);
}
export function silentJsonStringify(tail: SQLStatement) {
  log.print(JSON.stringify(tail));
}
export function silentOptionalText(tail: SQLStatement) {
  log.print(tail.text?.trim());
}
export function silentNewRegExp(tail: SQLStatement) {
  log.print(tail.text.replace(new RegExp("\\s+", "g"), " "));
}
export function silentForOfValues(tail: SQLStatement) {
  for (const v of tail.values) log.print(v);
}
export function silentFuncExprCallback(tail: SQLStatement) {
  log.print(tail.values.map(function (v) { return typeof v; }));
}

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
export function writesThroughNested({ tail }: { tail: SQLStatement }) {
  log.print({ details: [tail] });
}
export function writesThroughOwnObject({ tail, writer }: { tail: SQLStatement; writer: { flush(text: string): void } }) {
  writer.flush(tail.text);
}
export function writesThroughOwnFunction(tail: SQLStatement, flush: (text: string) => void) {
  flush(tail.text);
}
export function writesThroughLocal({ tail }: { tail: SQLStatement }) {
  const held = tail;
  log.print(held);
}
export function writesThroughLocalObject({ tail }: { tail: SQLStatement }) {
  const held = { tail, print(text: string) {} };
  held.print(tail.text);
}
export function writesThroughUntyped(details: { text: SQLStatement }) {
  log.print(details.text);
}
export function writesThroughStrings({ tail }: { tail: SQLStatement }) {
  log.print(tail.strings);
}
export function writesByAssignment({ tail }: { tail: SQLStatement }) {
  tail.text = "SELECT 1 FOR UPDATE";
}
export function keepsLogsText(tail: SQLStatement) {
  other(tail.text);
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
export function writesThroughCallback(tail: SQLStatement) {
  tail.values.map(() => tail.append(" FOR UPDATE"));
}
export function writesByReturningBuilderInCallback(tail: SQLStatement) {
  other(() => tail);
}
export function writesInTryThrow(tail: SQLStatement) {
  try {
    throw tail;
  } catch (e) {
    other(e);
  }
}
export function writesInCatch(tail: SQLStatement) {
  try {
    log.print(tail.text);
  } catch {
    tail.append(" FOR UPDATE");
  }
}
export function writesDestructuredStrings(tail: SQLStatement) {
  const { strings } = tail;
  log.print(strings);
}
export async function writesAsyncAppend(tail: SQLStatement) {
  tail.append(" FOR UPDATE");
}
export async function writesAsyncCall(tail: SQLStatement) {
  await other(tail);
}
export function writesJsonReplacer(tail: SQLStatement) {
  log.print(JSON.stringify(tail, () => { tail.append(" FOR UPDATE"); }));
}
export function writesOptionalAppend(tail: SQLStatement) {
  tail?.append(" FOR UPDATE");
}
export function writesCallbackBlockReturn(tail: SQLStatement) {
  other(() => { const x = tail; return x; });
}
