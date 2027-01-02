function doFetch() {
  return fetch("/load");
}

class Item {
  constructor(public load: () => unknown) {}
}

const k = new Item(doFetch);

export function Page() {
  return k.load();
}
