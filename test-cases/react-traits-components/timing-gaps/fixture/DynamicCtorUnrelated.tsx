class Bag {
  constructor(opts) {
    Object.assign(this, opts);
  }
}

const bag = new Bag({ load: () => fetch("/bag") });

export function SafeUnrelated(items) {
  console.log("render");
  return items.map((x) => x);
}

export function BagCall() {
  return bag.load();
}
