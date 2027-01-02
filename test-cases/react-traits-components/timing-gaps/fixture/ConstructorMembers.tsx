function doFetch() {
  return fetch("/load");
}

function empty() {
  return null;
}

function wrap(fn) {
  return () => fn();
}

class ParamItem {
  constructor(public load: () => unknown) {}
}

class AssignedItem {
  constructor(fn) {
    this.load = fn;
  }
}

class AssignLiteralItem {
  constructor(fn) {
    Object.assign(this, { load: fn });
  }
}

class AssignSpreadItem {
  constructor(methods) {
    Object.assign(this, { title: "x" }, ...methods);
  }
}

class ComputedItem {
  constructor(key, fn) {
    this[key] = fn;
  }
}

class ChildItem extends ParamItem {}

class ChildWithCtor extends ParamItem {
  constructor(fn) {
    super(fn);
  }
}

class ThisCaller {
  constructor(public load: () => unknown) {}
  run() {
    return this.load();
  }
}

export function ParamProp() {
  const k = new ParamItem(doFetch);
  return k.load();
}

export function AssignedProp() {
  const k = new AssignedItem(doFetch);
  return k.load();
}

export function ObjectAssignLiteral() {
  const k = new AssignLiteralItem(doFetch);
  return k.load();
}

export function ObjectAssignSpread() {
  const k = new AssignSpreadItem([{ load: doFetch }]);
  return k.load();
}

export function ComputedAssign() {
  const k = new ComputedItem("load", doFetch);
  return k.load();
}

export function InheritedParamProp() {
  const k = new ChildItem(doFetch);
  return k.load();
}

export function InheritedWithCtor() {
  const k = new ChildWithCtor(doFetch);
  return k.load();
}

export function ThisMethodCall() {
  const k = new ThisCaller(doFetch);
  return k.run();
}

export function AliasedInstance() {
  const k = new ParamItem(doFetch);
  const alias = k;
  return alias.load();
}

export function AliasedMethod() {
  const k = new ParamItem(doFetch);
  const fn = k.load;
  return fn();
}

export function AliasedAssignedMethod() {
  const k = new AssignedItem(doFetch);
  const fn = k.load;
  return fn();
}

export function ConditionalInstance(flag) {
  const k = flag ? new ParamItem(doFetch) : new ParamItem(empty);
  return k.load();
}

export function ConditionalCtorArg(flag) {
  const k = new ParamItem(flag ? doFetch : empty);
  return k.load();
}

export function CallApplyBind() {
  const k = new ParamItem(doFetch);
  return k.load.call(k);
}

const defaultParamItem = new ParamItem(doFetch);

export function ParamDefault({ item = defaultParamItem }) {
  return item.load();
}

export function ReassignedInstance(flag) {
  let k = new ParamItem(doFetch);
  if (flag) k = new ParamItem(empty);
  return k.load();
}

export function ReassignedCtorArg(flag) {
  let fn = doFetch;
  if (flag) fn = empty;
  const k = new ParamItem(fn);
  return k.load();
}

export function ShadowedClass() {
  class ParamItem {
    constructor(public load: () => unknown) {}
  }
  const k = new ParamItem(empty);
  return k.load();
}

export function ShadowedFetch() {
  const k = new ParamItem(doFetch);
  function helper() {
    function doFetch() {
      return null;
    }
    return k.load();
  }
  return helper();
}

export function WrappedCtorArg() {
  const k = new ParamItem(wrap(doFetch));
  return k.load();
}

export function WrappedHelper() {
  function invoke(cb) {
    return cb();
  }
  const k = new ParamItem(doFetch);
  return invoke(k.load);
}

export function WrappedArrow() {
  const k = new ParamItem(doFetch);
  const run = () => k.load();
  return run();
}

export function DeferredMember() {
  const k = new ParamItem(doFetch);
  return <button onClick={k.load}>Go</button>;
}

export function SafeParamProp() {
  const k = new ParamItem(empty);
  return k.load();
}

export function SafeAssignedProp() {
  const k = new AssignedItem(empty);
  return k.load();
}
