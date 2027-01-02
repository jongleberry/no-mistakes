class Item {
  constructor() {
    Object.assign(this, { render: () => fetch("/load") });
  }
}
const item = new Item();

function show(column = item) { return column.render(); }
export function Page(props) { return show(props.column); }
