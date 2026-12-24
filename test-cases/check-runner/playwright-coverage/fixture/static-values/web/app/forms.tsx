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
