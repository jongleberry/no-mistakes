export class Item {}

export function plain(Item: string) {
  let x: Item;
}

export function local() {
  const Item = 1;
  let x: Item;
}

export function query(Item: string) {
  let x: typeof Item;
}

export function genuine() {
  let x: typeof Item;
}

export function hidden<Item>() {
  let x: Item;
}

export function runtime(Item: () => void) {
  Item();
}
