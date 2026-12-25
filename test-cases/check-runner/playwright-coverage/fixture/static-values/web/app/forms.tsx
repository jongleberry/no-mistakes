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
      <button data-testid={SHARED} />
      <button data-testid={inner} />
      <button data-testid={SAVE} />
      <button data-testid={fromHelper} />
      <button data-testid={closeId()} />
      <button data-testid={importedId()} />
      <button data-testid={IDS.remove} />
      <button data-testid={IDS["quoted-key"]} />
      <button data-testid={SHARED_IDS.open} />
      <button data-testid={fromMember} />
      <button data-testid={fromArrow} />
      <button data-testid={fromComputed} />
      <button data-testid={DIRECT_KINDS[kind]} />
      <button data-testid={LATER} />
      <button data-testid={big ? "ternary-on" : "ternary-off"} />
      <button data-testid={mode} />
      <button data-testid={OUTSIDE} />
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
      <button data-testid={toneId(on)} />
      <button data-testid={badgeId(on)} />
      <button data-testid={maybeId()} />
      <button data-testid={size} />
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
      <button data-testid={rank} />
      <a data-testid={rank} />
      <button data-testid={moodId(true)} />
      <a data-testid={moodId(true)} />
      <button data-testid={imported} />
      <a data-testid={imported} />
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
      <button data-testid={row} />
      <button data-testid={kindId(kind)} />
      <button data-testid={tabId("title")} />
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
      <button data-testid={onceMark()} />
      <a data-testid={onceMark()} />
      <button data-testid={importedTone(true)} />
      <button data-testid={aliasSeal(true)} />
      <button data-testid={sealedStamp()} />
      <button data-testid={seal(true)} />
    </form>
  );
}
