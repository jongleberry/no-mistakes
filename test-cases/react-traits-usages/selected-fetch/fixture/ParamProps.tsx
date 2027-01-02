function load() { return fetch("/load"); }
class Item {
  constructor(public render: () => unknown) {}
}
const item = new Item(load);

export function Page({ column = item }) {
  return column.render();
}
