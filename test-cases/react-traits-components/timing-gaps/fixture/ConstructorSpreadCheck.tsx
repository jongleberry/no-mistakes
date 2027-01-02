declare const extra: unknown[];

function loadOrders() {
  return fetch("/orders");
}

function empty() {
  return null;
}

const spreadPair = [0, loadOrders] as const;

class ParamItem {
  constructor(_id: unknown, public load: () => unknown) {}
}

class AssignedItem {
  load: () => unknown;
  constructor(_id: unknown, fn: () => unknown) {
    this.load = fn;
  }
}

const paramBefore = new ParamItem(...spreadPair, empty);
const paramAfter = new ParamItem(0, loadOrders, ...extra);
const assignedBefore = new AssignedItem(...spreadPair, empty);
const assignedAfterSafe = new AssignedItem(0, empty, ...extra);

export function ParamBefore() {
  return paramBefore.load();
}

export function ParamAfter() {
  return paramAfter.load();
}

export function AssignedBefore() {
  return assignedBefore.load();
}

export function AssignedAfterSafe() {
  return assignedAfterSafe.load();
}
