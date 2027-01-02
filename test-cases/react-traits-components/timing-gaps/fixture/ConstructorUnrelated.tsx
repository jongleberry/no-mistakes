class Other {
  constructor(public title: string) {}
}

const o = new Other("hi");

export function OtherFetch() {
  return fetch("/other");
}

export function SafeCaller(props) {
  return props.api.load();
}

export function SafeBuiltin() {
  return o.toString();
}
