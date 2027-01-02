class Item {
  constructor(key) {
    this[key] = () => fetch("/computed");
  }
}
const item = new Item("render");

export function Computed(column = item) {
  return column.render.bind(column)();
}
