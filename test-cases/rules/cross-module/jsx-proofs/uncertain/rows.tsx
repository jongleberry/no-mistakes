import type { Entry as Row, Palette, Alias, Mixed, Duplicate } from "./types";
import type { Missing } from "./absent";

declare const flag: boolean;
declare const unknown: unknown;
declare function leak(value: unknown): void;
type Props = { entries: Row[]; single: Palette };
export function Rows({ entries, single: swatch }: Props) {
  return <>
    <button>{swatch.code} {swatch.pinned} {swatch.size}</button>
    {entries.length === 0 ? null : entries.map(row => (
      <button title={row.caption}>{row.caption ?? "Empty"}</button>
    ))}
  </>;
}
export function Fields(row: Row) {
  return <button>{row.caption} {row.extra} {row.children}</button>;
}
export function Unavailable(row: Missing) {
  return <button>{row.caption}</button>;
}
export function Changed(row: Row) {
  row = other;
  return <button>{row.caption}</button>;
}
export function Write(row: Row) {
  row.caption = unknown as string;
  return <button>{row.caption}</button>;
}
export function AliasEscape(row: Row) {
  const alias = row;
  leak(alias);
  return <button>{row.caption} {alias.caption}</button>;
}
export function Shadow() {
  type Row = { caption: unknown };
  return (row: Row) => <button>{row.caption}</button>;
}
export function Optional(row: Row) {
  return <button>{row?.caption}</button>;
}
export function Choice(row: Row) {
  return <button>{flag ? row.caption : unknown} {flag ? row.caption : <a href="/">Go</a>}</button>;
}
export function MixedRows(a: Alias, b: Mixed, c: Duplicate) {
  return <button>{a.caption} {b.caption} {c.caption}</button>;
}
interface Inline { data: Array<{ title: string; id: number }> }
export function InlineRows({ data }: Inline) {
  return data.length > 0 && data.map(item => <button>{item.title} {item.id}</button>);
}
export function LiteralRows(data: ReadonlyArray<Row>) {
  return data.map(item => <button>{item.caption}</button>);
}
export function Escape(data: Row[]) {
  leak(data);
  return data.map(item => <button>{item.caption}</button>);
}
export function Replaced(data: Row[]) {
  return data.map(item => {
    item = other;
    return <button>{item.caption}</button>;
  });
}
export function ShadowArray<Array>(data: Array<Row>) {
  return data.map(item => <button>{item.caption}</button>);
}
export const uncertain = <>
  {["one", unknown].map(value => <button>{value}</button>)}
  {["one"].map?.(value => <button>{value}</button>)}
  {["one"]?.map(value => <button>{value}</button>)}
  {["one"].map((value = unknown) => <button>{value}</button>)}
  {["one"].map(value => { value = unknown; return <button>{value}</button>; })}
  {["one"].map(value => <button>{flag ? value : <button />}</button>)}
  {["one"].map(value => <button>{flag ? value : unknown}</button>)}
  {["one"].map(value => <button>{value}</button>)}
</>;

export function Known({ part }: { part: { caption: string | null } }) {
  return <button>{part.caption}</button>;
}
export function Other(record: { caption: string; caption: unknown }) {
  return <button>{record.caption}</button>;
}
export function Reject(items: Row[]) {
  const alias = items;
  return alias.map(value => <button>{value.caption}</button>);
}
export function Uncertain(items: Row[]) {
  return items?.map(value => <button>{value.caption}</button>);
}
export function Opaque(items: Row[]) {
  return items.map(value => {
    leak(value);
    return <button>{value.caption}</button>;
  });
}
export function Several(item: Row) {
  return <button>{flag ? item.extra : item.extra}</button>;
}
export const label = (props: { children: unknown }) => <button>{props.children}</button>;

export function Nullable({ caption }: { caption: string | null }) {
  return <button>{caption}</button>;
}
