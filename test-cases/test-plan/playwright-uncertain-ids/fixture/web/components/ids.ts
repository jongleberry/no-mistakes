export function cardId(name?: string) {
  return name || "card-empty";
}

export function assertNever(value: never): never {
  throw new Error(`unexpected ${value}`);
}

export let currentId = "current-first";
export function setCurrentId(next: string) {
  currentId = next;
}

export const TABS = { home: "tab-home", other: "tab-other" };
export function renameHome(next: string) {
  TABS.home = next;
}

export const HIDDEN = { save: "hidden-save", drop: "hidden-drop" };
export function renameDrop(next: string) {
  HIDDEN.drop = next;
}
