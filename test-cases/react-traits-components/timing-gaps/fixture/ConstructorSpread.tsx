declare const extra: unknown[];

function loadOrders() {
  return fetch("/orders");
}

function empty() {
  return null;
}

function wrap(fn: () => unknown) {
  return () => fn();
}

function invoke(fn: () => unknown) {
  return fn();
}

const spreadPair = [0, loadOrders] as const;
const spreadSingle = [loadOrders] as const;

class ParamLoader {
  constructor(_id: unknown, public load: () => unknown) {}
}

class AssignedLoader {
  load: () => unknown;
  constructor(_id: unknown, fn: () => unknown) {
    this.load = fn;
  }
}

class AssignedDefaultLoader {
  load: () => unknown;
  constructor(_id: unknown, fn: () => unknown = empty) {
    this.load = fn;
  }
}

class AssignedClosureLoader {
  load: () => unknown;
  constructor(_id: unknown, fn: () => unknown) {
    this.load = () => invoke(fn);
  }
}

class AssignedWrappedLoader {
  load: () => unknown;
  constructor(_id: unknown, fn: () => unknown) {
    this.load = wrap(fn);
  }
}

class AssignedWrappedAliasLoader {
  load: () => unknown;
  constructor(_id: unknown, fn: () => unknown) {
    const saved = fn;
    this.load = wrap(saved);
  }
}

class AssignedJsxLoader {
  view: () => unknown;
  constructor(_id: unknown, Child: () => unknown) {
    this.view = () => <Child />;
  }
}

class AssignedExtraParamLoader {
  load: () => unknown;
  constructor(_id: unknown, fn: () => unknown, _note?: unknown) {
    this.load = fn;
  }
}

const paramBefore = new ParamLoader(...spreadPair, empty);
const paramAt = new ParamLoader(0, ...spreadSingle);
const paramAfterFetch = new ParamLoader(0, loadOrders, ...extra);
const paramAfterSafe = new ParamLoader(0, empty, ...extra);

const assignedBefore = new AssignedLoader(...spreadPair, empty);
const assignedAt = new AssignedLoader(0, ...spreadSingle);
const assignedDefaultBefore = new AssignedDefaultLoader(...spreadPair);
const assignedDefaultAfterSafe = new AssignedDefaultLoader(0, undefined, ...extra);
const assignedClosureBefore = new AssignedClosureLoader(...spreadPair, empty);
const assignedWrappedBefore = new AssignedWrappedLoader(...spreadPair, empty);
const assignedWrappedAliasBefore = new AssignedWrappedAliasLoader(...spreadPair, empty);
const assignedWrappedAliasAfterSafe = new AssignedWrappedAliasLoader(0, empty, ...extra);
const assignedJsxBefore = new AssignedJsxLoader(...spreadPair, empty);
const assignedJsxAfterSafe = new AssignedJsxLoader(0, empty, ...extra);
const assignedAfterFetch = new AssignedLoader(0, loadOrders, ...extra);
const assignedAfterSafe = new AssignedLoader(0, empty, ...extra);
const assignedExtraParamAfterSafe = new AssignedExtraParamLoader(0, empty, ...extra);

export function ParamSpreadBefore() {
  return paramBefore.load();
}

export function ParamSpreadAt() {
  return paramAt.load();
}

export function ParamSpreadAfterFetch() {
  return paramAfterFetch.load();
}

export function ParamSpreadAfterSafe() {
  return paramAfterSafe.load();
}

export function ParamSpreadBeforeDeferred() {
  return <button onClick={() => paramBefore.load()}>Go</button>;
}

export function AssignedSpreadBefore() {
  return assignedBefore.load();
}

export function AssignedSpreadAt() {
  return assignedAt.load();
}

export function AssignedDefaultSpreadBefore() {
  return assignedDefaultBefore.load();
}

export function AssignedDefaultSpreadAfterSafe() {
  return assignedDefaultAfterSafe.load();
}

export function AssignedClosureSpreadBefore() {
  return assignedClosureBefore.load();
}

export function AssignedWrappedSpreadBefore() {
  return assignedWrappedBefore.load();
}

export function AssignedWrappedAliasSpreadBefore() {
  return assignedWrappedAliasBefore.load();
}

export function AssignedWrappedAliasSpreadAfterSafe() {
  return assignedWrappedAliasAfterSafe.load();
}

export function AssignedJsxSpreadBefore() {
  return assignedJsxBefore.view();
}

export function AssignedJsxSpreadAfterSafe() {
  return assignedJsxAfterSafe.view();
}

export function AssignedJsxSpreadBeforeDeferred() {
  return <button onClick={() => assignedJsxBefore.view()}>Go</button>;
}

export function AssignedSpreadAfterFetch() {
  return assignedAfterFetch.load();
}

export function AssignedSpreadAfterSafe() {
  return assignedAfterSafe.load();
}

export function AssignedExtraParamSpreadAfterSafe() {
  return assignedExtraParamAfterSafe.load();
}

export function AssignedSpreadBeforeDeferred() {
  return <button onClick={() => assignedBefore.load()}>Go</button>;
}
