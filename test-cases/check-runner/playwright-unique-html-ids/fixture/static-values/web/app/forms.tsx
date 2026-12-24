import { OUTSIDE } from "../../shared/outside";
import { LATER, SHARED, SHARED_IDS, importedId } from "./ids";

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
