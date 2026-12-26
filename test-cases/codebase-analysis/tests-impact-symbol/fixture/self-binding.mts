export class Item {
  static make() {
    return new Item();
  }
}

export class Other {}

export function expression() {
  const Local = class Other {
    static make() {
      return new Other();
    }
  };
  return Local;
}

export function nested() {
  class Other {
    static make() {
      return new Other();
    }
  }
  return Other;
}

export function direct() {
  return new Item();
}

export function recur(step: number): number {
  return step ? recur(step - 1) : 0;
}

export function unrelated() {
  function recur() {}
  recur();
}
