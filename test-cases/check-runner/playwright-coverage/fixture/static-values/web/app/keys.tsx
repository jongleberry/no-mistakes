import { exportedPick, SAVE_KEY, SHARED_STEPS } from "./key-names";

// A key that never changes names one member. The other one is not on the page.
const STEPS = { 1: "step-first", 2: "step-second" };
const ACTIONS = { save: "action-save", drop: "action-drop" };
const KEY = "save";
const LEVELS = { 1: "level-low", 2: "level-high" };
const TOP = 2;
const HIGHEST = TOP;

export function FixedKeys() {
  return (
    <form>
      <button data-testid={STEPS[1]} />
      <button data-testid={ACTIONS[KEY]} />
      <button data-testid={LEVELS[HIGHEST]} />
      <button data-testid={SHARED_STEPS[1]} />
    </form>
  );
}

// The value of an imported key or an enum is not read, so each member may be it.
const FAR = { save: "far-key-save", drop: "far-key-drop" };
enum Mode {
  Save = "save",
}
const MODES = { save: "mode-save", drop: "mode-drop" };

export function KeysFromElsewhere() {
  return (
    <form>
      <button data-testid={FAR[SAVE_KEY]} />
      <button data-testid={MODES[Mode.Save]} />
    </form>
  );
}

// A destructured name is the member it takes.
const PICKS = { save: "pick-save", drop: "pick-drop", spare: "pick-spare" };
const { save, drop: dropped } = PICKS;

export function Destructured() {
  const { 2: second } = SHARED_STEPS;
  return (
    <form>
      <button data-testid={save} />
      <button data-testid={dropped} />
      <button data-testid={second} />
      <button data-testid={exportedPick} />
    </form>
  );
}
