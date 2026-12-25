export const SHARED = "shared";
export const SHARED_IDS = { open: "imported-member", other: "imported-other-member" } as const;
export const importedId = () => "imported-helper";

const LATER = "exported-later";
export { LATER };

export const PROP_NAMED = "prop-named";
export const MAP = { only: "prop-map" };

export const TABLE = { save: "exported-any", other: "exported-other" };
TABLE.save = window.name;

export const importedCard = (name?: string) => (name ? `card-${name}` : "imported-card-fallback");
export let importedCurrent = "imported-reassigned";
export function setImported(next: string) {
  importedCurrent = next;
}

export const importedFlag = (on: boolean) => (on ? "imported-flag-on" : "imported-flag-off");
export const IMPORTED_PANES = { left: "imported-pane-left", right: "imported-pane-right" };
export function importedRank(top: boolean) {
  return top ? "imported-rank-top" : "imported-rank-rest";
}

const farDoorId = (open: boolean) => (open ? "far-door-open" : "far-door-closed");
export const importedOpenDoor = () => farDoorId(true);
export const importedClosedDoor = () => farDoorId(false);
const FAR_SLOTS = { a: "far-slot-a", b: "far-slot-b" };
export const importedHeadSlot = (key: "a" | "b") => FAR_SLOTS[key];
export const importedFootSlot = (key: "a" | "b") => FAR_SLOTS[key === "a" ? "b" : "a"];

export const importedTone = (on: boolean) => (on ? "shared-tone-on" : "shared-tone-off");

export const IMPORTED_MIXED = { home: "imported-mixed-home", user: `mixed-${window.name}` };
