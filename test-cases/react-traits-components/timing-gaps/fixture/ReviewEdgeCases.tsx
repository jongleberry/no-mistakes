declare const flag: boolean;

function doFetch() {
  return fetch("/edge");
}

function empty() {
  return null;
}

export function ConflictingCapturesSecond() {
  const make = (cb) => () => cb();
  const second = (_a, b) => b();
  second(
    make(() => null),
    make(doFetch),
  );
  return null;
}

export function ConflictingCapturesFirst() {
  const make = (cb) => () => cb();
  const first = (a, _b) => a();
  first(
    make(doFetch),
    make(() => null),
  );
  return null;
}

class AliasInCtor {
  constructor() {
    this.load = () => fetch("/ctor-alias");
    const run = this.load;
    run();
  }
}

class SafeAliasInCtor {
  constructor() {
    this.load = () => null;
    const run = this.load;
    run();
  }
}

class ParamAliasInMethod {
  constructor(public load: () => unknown) {}
  run() {
    const fn = this.load;
    return fn();
  }
}

const paramAliasItem = new ParamAliasInMethod(doFetch);

export function CtorThisAlias() {
  new AliasInCtor();
  return null;
}

export function CtorThisAliasSafe() {
  new SafeAliasInCtor();
  return null;
}

export function MethodParamThisAlias() {
  return paramAliasItem.run();
}

class BaseParam {
  constructor(public load: () => unknown) {}
}

class ChildCondField extends BaseParam {
  load = flag ? doFetch : empty;
}

class ChildSafeField extends BaseParam {
  load = empty;
}

class ChildProtoMethod extends BaseParam {
  load() {
    return null;
  }
}

const condFieldItem = new ChildCondField(empty);
const safeFieldItem = new ChildSafeField(doFetch);
const protoMethodItem = new ChildProtoMethod(doFetch);

export function DerivedConditionalField() {
  return condFieldItem.load();
}

export function DerivedSafeField() {
  return safeFieldItem.load();
}

export function DerivedProtoMethod() {
  return protoMethodItem.load();
}
