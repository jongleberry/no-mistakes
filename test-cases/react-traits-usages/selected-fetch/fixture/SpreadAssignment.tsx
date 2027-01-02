class Item {
  constructor(methods) {
    Object.assign(this, { title: "name" }, ...methods);
  }
}
const item = new Item([{ render: () => fetch("/load") }]);

export function Page(column = item) { return column.render(); }
