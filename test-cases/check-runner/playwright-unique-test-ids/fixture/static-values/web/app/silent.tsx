import { MAP, PROP_NAMED } from "./ids";

const WRITTEN = { save: "written-map" };
WRITTEN.save = window.name;
const SPREAD = { save: "spread-map", ...window.overrides };
const PARTIAL = { save: "partial-map" };
const echo = (value: string) => value;

export function Shadowed({ PROP_NAMED }: { PROP_NAMED: string }) {
  return <button data-testid={PROP_NAMED} />;
}

export function Callback({ items }: { items: string[] }) {
  const local = "callback-local";
  return items.map((local) => <button key={local} data-testid={local} />);
}

export function Reassigned(props: { id: string }) {
  let changed = "changed";
  changed = props.id;
  return <button data-testid={changed} />;
}

export function MapProp({ MAP }: { MAP: string }) {
  return <button data-testid={MAP} />;
}

export function Mixed({ big, other }: { big: boolean; other: () => string }) {
  let mixed: string;
  if (big) {
    mixed = "mixed-branch";
  } else {
    mixed = other();
  }
  return <button data-testid={mixed} />;
}

export function Objects() {
  return (
    <form>
      <button data-testid={WRITTEN.save} />
      <button data-testid={SPREAD.save} />
      <button data-testid={PARTIAL.missing} />
      <button data-testid={echo("echoed-argument")} />
      <button data-testid={PARTIAL} />
    </form>
  );
}
