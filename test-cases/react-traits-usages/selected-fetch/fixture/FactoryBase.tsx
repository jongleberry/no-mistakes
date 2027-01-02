class Parent extends getBase() {}
class Child extends Parent {
  request() { return fetch("/child"); }
}

export function Derived(flag, other) {
  const item = flag ? new Child() : other;
  return item.render();
}
