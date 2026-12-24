import { OUTSIDE } from "../../shared/outside";
import { LATER, SHARED, SHARED_IDS, importedId, importedRank } from "./ids";
import { importedTone } from "./ids";
import seal, { aliasSeal, sealedStamp } from "./badges";

const SAVE = "module-const";
const IDS = { remove: "module-member", "quoted-key": "quoted-member", init: "member-init" } as const;
const KINDS = { one: "computed-one", two: "computed-two" };
const DIRECT_KINDS = { one: "direct-computed" };
const closeId = () => "direct-helper";
function openId() {
  return "helper-init";
}
const arrowId = () => "arrow-init";

export function Forms({ kind, big }: { kind: keyof typeof KINDS; big: boolean }) {
  const inner = "component-const";
  const fromHelper = openId();
  const fromArrow = arrowId();
  const fromMember = IDS.init;
  const fromComputed = KINDS[kind];
  let mode: string;
  if (big) {
    mode = "if-branch";
  } else {
    mode = "else-branch";
  }
  return (
    <form>
      <button id={SHARED} />
      <button id={inner} />
      <button id={SAVE} />
      <button id={fromHelper} />
      <button id={closeId()} />
      <button id={importedId()} />
      <button id={IDS.remove} />
      <button id={IDS["quoted-key"]} />
      <button id={SHARED_IDS.open} />
      <button id={fromMember} />
      <button id={fromArrow} />
      <button id={fromComputed} />
      <button id={DIRECT_KINDS[kind]} />
      <button id={LATER} />
      <button id={big ? "ternary-on" : "ternary-off"} />
      <button id={mode} />
      <button id={OUTSIDE} />
    </form>
  );
}

// Helpers whose every return can be read, and one without parameters.
const toneId = (on: boolean) => (on ? "tone-on" : "tone-off");
const badgeId = (on: boolean) => (on ? "badge-on" : null);
const maybeId = () => window.name || "parameterless-fallback";
function sizeId(size: number) {
  switch (size) {
    case 1:
      return "size-small";
    default:
      return "size-large";
  }
}

export function Helpers({ on }: { on: boolean }) {
  const size = sizeId(2);
  return (
    <form>
      <button id={toneId(on)} />
      <button id={badgeId(on)} />
      <button id={maybeId()} />
      <button id={size} />
    </form>
  );
}

// One evaluation used twice, and calls with the same literals, collide.
const rankId = (top: boolean) => (top ? "rank-top" : "rank-rest");
const moodId = (up: boolean) => (up ? "mood-up" : "mood-down");

export function Reused({ on }: { on: boolean }) {
  const rank = rankId(on);
  const imported = importedRank(on);
  return (
    <form>
      <button id={rank} />
      <a id={rank} />
      <button id={moodId(true)} />
      <a id={moodId(true)} />
      <button id={imported} />
      <a id={imported} />
    </form>
  );
}

// Reaching the end of a helper returns no string; the other results stay.
function stateId(state: string) {
  if (state === "open") return "row-open";
  if (state === "closed") return "row-closed";
}
function kindId(kind: "a" | "b"): string {
  switch (kind) {
    case "a":
      return "kind-a";
    case "b":
      return "kind-b";
  }
}
function tabId(name?: string) {
  if (!name) return "tab-fallback";
}

export function Ends({ state, kind }: { state: string; kind: "a" | "b" }) {
  const row = stateId(state);
  return (
    <form>
      <button id={row} />
      <button id={kindId(kind)} />
      <button id={tabId("title")} />
    </form>
  );
}

// The same function with the same literals is one evaluation: one helper called
// twice, and an imported one called here, in writes.tsx or where it is declared.
const markId = (on: boolean) => (on ? "mark-on" : "mark-off");
const onceMark = () => markId(true);

export function Same() {
  return (
    <form>
      <button id={onceMark()} />
      <a id={onceMark()} />
      <button id={importedTone(true)} />
      <button id={aliasSeal(true)} />
      <button id={sealedStamp()} />
      <button id={seal(true)} />
    </form>
  );
}
