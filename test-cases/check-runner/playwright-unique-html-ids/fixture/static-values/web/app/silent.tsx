import { importedCard, importedCurrent, MAP, PROP_NAMED } from "./ids";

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

// A helper with parameters that can return something unreadable gives nothing:
// what it returns for one call is not what another call gets.
const cardId = (name?: string) => (name ? `card-${name}` : "card-fallback");
function panelId(name?: string) {
  if (!name) return "panel-fallback";
  return `panel-${name}`;
}
const rowId = (name?: string) => name || "row-fallback";
function tabId(name?: string) {
  if (!name) return "tab-fallback";
}

export function Fallbacks() {
  const panel = panelId("title");
  return (
    <form>
      <button id={cardId("title")} />
      <button id={cardId("body")} />
      <button id={panel} />
      <button id={rowId("title")} />
      <button id={tabId("title")} />
      <button id={importedCard("title")} />
    </form>
  );
}

// A module name that is written after its declaration holds anything.
let current = "module-reassigned";
export function setCurrent(next: string) {
  current = next;
}
let flagged = "module-conditional";
if (window.name) flagged = window.name;

export function Module() {
  return (
    <form>
      <button id={current} />
      <button id={flagged} />
      <button id={importedCurrent} />
    </form>
  );
}
