import { describe, mixed, mutable, pending, stream } from "./helpers";
import { describe as missing } from "./missing";
import type { describe as erased } from "./helpers";
const alias = describe;
function local(value: number): string {
  try {
    const text = `#${value}`;
    return short ? text : "long";
  } catch {
    return "unknown";
  }
}
export const calls = <button>
  {local(3)}
  {alias()}
  {describe?.()}
  {missing()}
  {erased()}
  {mixed()}
  {mutable()}
  {pending()}
  {stream()}
  {ready ? describe() : unknown}
  {ready ? describe() : <button />}
</button>;
export function shadow(describe, alias) {
  return <button>{describe()}{alias()}</button>;
}
type Code = "a" | "b" | number | null | undefined;
interface Details { title: string; code: Code; visible: boolean }
type Row = { title: string | null };
export function Reads({ row, details, count: n = 1 }: { row: Row; details: Details; count?: number }) {
  const label = row.title;
  return <button title={details.title}>
    {row?.title ? row.title : label}
    {details.visible && details.code}
    {n}
  </button>;
}
export function Unsafe({ row, other, title = <button /> }: { row: Row; other: Row; title?: string }) {
  row.title = unknown;
  change(other);
  return <button>
    {row.title}
    {other?.title}
    {title}
  </button>;
}
export function Rebound({ value }: { value: Code }) {
  value = unknown;
  return <button>{value}</button>;
}
export function Masked<Code>(value: Code) {
  return <button>{value}</button>;
}
export function Alias({ row }: { row: Row }) {
  const copy = row;
  copy.title = unknown;
  return <button>{row.title}</button>;
}
export function Entries({ rows }: { rows: Array<{ id: string; label: string | null }> }) {
  return rows.map(row => <button key={row.id}>{row.label}</button>);
}
export function Optional(rows: Row[]) {
  return rows?.map(row => <a href="/">{row.title}</a>);
}
export function Custom<Array>(rows: Array) {
  return rows.map(row => <button>{row.title}</button>);
}
export function Changed(rows: Row[]) {
  replace(rows);
  return rows.map(row => <button>{row.title}</button>);
}
export function Branch(rows: Row[]) {
  return rows.map(row => {
    row = unknown;
    return <button>{row.title}</button>;
  });
}
export const factory = register(({ children: body }) => <button>{body}</button>);
export const opaque = <button><Unknown />{getText()} {item?.title}</button>;
export const spread = <button {...options} />;

function identity(text: string) { return text; }
const conditional = ok ? describe : mixed;
let assigned = describe;
assigned = mixed;
const { rename } = describe;
export const unproven = <button>
  {identity(<button /> as any)}
  {identity(ready ? "plain" : <button />)}
  {identity(...inputs)}
  {conditional()}
  {assigned()}
  {rename()}
</button>;
export function AliasCalls(row: Row) {
  const pick = row.title;
  return <a href="/">{pick}</a>;
}
export function Combined({ value }: Details & { value: string }) {
  return <button>{value}</button>;
}
export function Conflict({ value }: { value: string } & { value: unknown }) {
  return <button>{value}</button>;
}
export function Mutate(row: Row) {
  row.replace();
  return <button>{row.title}</button>;
}
export function OptionalCall(rows: Row[]) {
  return rows.map?.(row => <button>{row.title}</button>);
}
export function Second(rows: Row[]) {
  return rows.map((row, i) => <button>{row.title}</button>);
}
export function Passing(rows: Row[]) {
  return iterate(row => <button>{row.title}</button>, rows.map);
}
export function NotMap(rows: Row[]) {
  return rows.filter(row => <button>{row.title}</button>);
}
export function Explicit(rows: Row[]) {
  return rows.map((row: unknown) => <button>{row.title}</button>);
}
export function Readonly(rows: ReadonlyArray<Row>) {
  return rows.map(({ title }) => <button>{title}</button>);
}
export function Guard(rows: Row[]) {
  return <button>{rows.map(row => <span>{row.title}</span>)}</button>;
}
export function Choices(source, props) {
  return <button>
    {source.label || getLabel()}
    {identity(props.children)}
    {identity(({ text: <button /> }).text)}
  </button>;
}
export function Forward(source) {
  return <button>{local(source.count)}</button>;
}
export function Untyped(props) {
  return <button>{identity(props.icon)}</button>;
}
function orElse(text: string | null, fallback: string) {
  return text ?? fallback;
}
export function Fallback(props: { title: string | null; icon: any }) {
  return <a href="/">
    {identity(props.icon)}
    {orElse(props.title, props.icon)}
    {orElse(props.title, "Open")}
  </a>;
}
export function Icons(rows: { icon: unknown }[]) {
  return rows.map(row => <button>{identity(row.icon)}</button>);
}
