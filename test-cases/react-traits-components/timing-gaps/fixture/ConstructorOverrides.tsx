function doFetch() {
  return fetch("/override");
}

function empty() {
  return null;
}

class FieldItem {
  load = empty;
  constructor(fn) {
    this.load = fn;
  }
}

class MethodItem {
  load() {
    return null;
  }
  constructor(fn) {
    this.load = fn;
  }
}

class DynamicFieldItem {
  load = empty;
  constructor(opts) {
    Object.assign(this, opts);
  }
}

class ThisOverrideItem {
  load = empty;
  constructor(fn) {
    this.load = fn;
  }
  run() {
    return this.load();
  }
}

const fieldItem = new FieldItem(doFetch);
const methodItem = new MethodItem(doFetch);
const dynamicFieldItem = new DynamicFieldItem({ load: doFetch });
const thisOverrideItem = new ThisOverrideItem(doFetch);
const safeFieldItem = new FieldItem(empty);
const safeMethodItem = new MethodItem(empty);

export function FieldOverride() {
  return fieldItem.load();
}

export function MethodOverride() {
  return methodItem.load();
}

export function DynamicFieldOverride() {
  return dynamicFieldItem.load();
}

export function ThisFieldOverride() {
  return thisOverrideItem.run();
}

export function SafeFieldOverride() {
  return safeFieldItem.load();
}

export function SafeMethodOverride() {
  return safeMethodItem.load();
}
