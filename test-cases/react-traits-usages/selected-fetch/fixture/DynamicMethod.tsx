const key = "render";
class Item {
  [key]() { return fetch("/method"); }
}
const item = new Item();

export function Dynamic(column = item) {
  return column.render();
}
