import { equal } from 'node:assert/strict'

function verify() {
  equal(1, 1)
  return 'run'
}

export function computedMethodCall() {
  const registry = {
    [verify()]() {},
  }
  void registry
}

export function computedFunctionCall() {
  const registry = {
    [verify()]: function () {},
  }
  void registry
}

export function computedArrowCall() {
  const registry = {
    [verify()]: () => {},
  }
  void registry
}

export function computedMethodSpreadGetter() {
  const registry = {
    [{ ...{ get key() { verify(); return 'run' } } }.key]() {},
  }
  void registry
}

export function computedFunctionSpreadGetter() {
  const registry = {
    [{ ...{ get key() { verify(); return 'run' } } }.key]: function () {},
  }
  void registry
}

export function computedArrowSpreadGetter() {
  const registry = {
    [{ ...{ get key() { verify(); return 'run' } } }.key]: () => {},
  }
  void registry
}

export function uninvokedMethodBody() {
  const registry = {
    run() { verify() },
  }
  void registry
}

export function uninvokedFunctionBody() {
  const registry = {
    run: function () { verify() },
  }
  void registry
}

export function uninvokedArrowBody() {
  const registry = {
    run: () => { verify() },
  }
  void registry
}
