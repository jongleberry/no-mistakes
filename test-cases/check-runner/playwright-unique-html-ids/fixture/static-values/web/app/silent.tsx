import { importedCard, importedCurrent, MAP, PROP_NAMED } from "./ids";
import { importedFlag, IMPORTED_PANES } from "./ids";
import { importedOpenDoor, importedClosedDoor } from "./ids";
import { importedHeadSlot, importedFootSlot } from "./ids";
import { cardSlug } from "./slug";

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

// A helper with parameters that can return something unreadable gives uncertain
// values: what it returns for one call is not what another call gets.
const cardId = (name?: string) => (name ? `card-${name}` : "card-fallback");
function panelId(name?: string) {
  if (!name) return "panel-fallback";
  return `panel-${name}`;
}
const rowId = (name?: string) => name || "row-fallback";

export function Fallbacks() {
  const panel = panelId("title");
  return (
    <form>
      <button id={cardId("title")} />
      <button id={cardId("body")} />
      <button id={panel} />
      <button id={rowId("title")} />
      <button id={importedCard("title")} />
    </form>
  );
}

// A module name that is written after its declaration may hold anything.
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

// Two evaluations of one helper or map may give different strings.
const flagId = (on: boolean) => (on ? "flag-on" : "flag-off");
const PANES = { left: "pane-left", right: "pane-right" };
// The imported branch has no value, so the other string is uncertain.
const noteId = (name?: string) => (name ? cardSlug(name) : "note-fallback");

export function Evaluations({ left, right }: { left: "left"; right: "right" }) {
  return (
    <form>
      <button id={flagId(true)} />
      <button id={flagId(false)} />
      <button id={PANES[left]} />
      <button id={PANES[right]} />
      <button id={importedFlag(true)} />
      <button id={importedFlag(false)} />
      <button id={IMPORTED_PANES[left]} />
      <button id={IMPORTED_PANES[right]} />
      <button id={noteId("title")} />
      <button id={noteId("body")} />
    </form>
  );
}

// Nor do two stored results of different calls.
function edgeId(top: boolean) {
  return top ? "edge-top" : "edge-bottom";
}

export function Edges() {
  const first = edgeId(true);
  const second = edgeId(false);
  return (
    <form>
      <button id={first} />
      <button id={second} />
    </form>
  );
}

// Two helpers over one helper or map are two evaluations, even with equal literals.
const doorId = (open: boolean) => (open ? "door-open" : "door-closed");
const openDoor = () => doorId(true);
const closedDoor = () => doorId(false);
const SLOTS = { a: "slot-a", b: "slot-b" };
const headSlot = (key: "a" | "b") => SLOTS[key];
const footSlot = (key: "a" | "b") => SLOTS[key === "a" ? "b" : "a"];

export function Wrappers() {
  return (
    <form>
      <button id={openDoor()} />
      <button id={closedDoor()} />
      <button id={headSlot("a")} />
      <button id={footSlot("a")} />
      <button id={importedOpenDoor()} />
      <button id={importedClosedDoor()} />
      <button id={importedHeadSlot("a")} />
      <button id={importedFootSlot("a")} />
    </form>
  );
}
