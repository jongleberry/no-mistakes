class Item {
  constructor() {
    this.render = () => fetch("/assigned");
  }
}
const item = new Item();

export function Assigned(column = item) {
  return column.render.apply(column, []);
}
