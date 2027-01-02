function load() { return fetch("/unused"); }
class Item {
  constructor(render, public title: string) {
    Object.assign({}, { render });
    Object.assign(this, { label: title });
  }
  update() { Object.assign(this, { render: load }); }
}
const item = new Item(load, "name");

export function Page(column) { return column.render(); }
