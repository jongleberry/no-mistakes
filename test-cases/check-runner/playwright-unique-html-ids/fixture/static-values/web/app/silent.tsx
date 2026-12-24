import { MAP, PROP_NAMED } from "./ids";

const WRITTEN = { save: "written-map" };
WRITTEN.save = window.name;
const SPREAD = { save: "spread-map", ...window.overrides };
const PARTIAL = { save: "partial-map" };
const echo = (value: string) => value;

export function Shadowed({ PROP_NAMED }: { PROP_NAMED: string }) {
  return <button id={PROP_NAMED} />;
}

export function Callback({ items }: { items: string[] }) {
  const local = "callback-local";
  return items.map((local) => <button key={local} id={local} />);
}

export function Reassigned(props: { id: string }) {
  let changed = "changed";
  changed = props.id;
  return <button id={changed} />;
}

export function MapProp({ MAP }: { MAP: string }) {
  return <button id={MAP} />;
}

export function Mixed({ big, other }: { big: boolean; other: () => string }) {
  let mixed: string;
  if (big) {
    mixed = "mixed-branch";
  } else {
    mixed = other();
  }
  return <button id={mixed} />;
}

export function Objects() {
  return (
    <form>
      <button id={WRITTEN.save} />
      <button id={SPREAD.save} />
      <button id={PARTIAL.missing} />
      <button id={echo("echoed-argument")} />
      <button id={PARTIAL} />
    </form>
  );
}
