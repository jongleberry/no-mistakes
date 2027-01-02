export function Bound(flag) {
  class A { render() { return fetch("/a"); } }
  class B { render() { return fetch("/b"); } }
  const k = flag ? new A() : new B();
  return k.render();
}

export function Direct(flag) {
  class A { render() { return fetch("/direct"); } }
  return (flag ? new A() : null)?.render();
}

export function Nullish(a) {
  class K { render() { return fetch("/nullish"); } }
  return (a ?? new K()).render();
}

export function Logical(a) {
  class K { render() { return fetch("/logical"); } }
  const k = a || new K();
  return k.render();
}

export function Callback() {
  class K { render() { return fetch("/callback"); } }
  return [new K()].map(k => k.render());
}

export function Computed(key) {
  class K {
    constructor() { this[key](); }
    render() { return fetch("/computed"); }
  }
  new K();
  return null;
}

export function Heritage(flag) {
  class Base { data = fetch("/heritage"); }
  class K extends (flag ? Base : Object) {}
  new K();
  return null;
}

export function Constructor(flag) {
  class A { data = fetch("/constructor"); }
  new (flag ? A : Object)();
  return null;
}

export function Tag(flag) {
  class A { render() { return fetch("/tag"); } }
  const K = flag ? A : "div";
  return <K />;
}

export function Opaque(show) {
  class Base { render() { return fetch("/escape"); } }
  class Child extends Base {}
  return show(new Child());
}

export function Reflective() {
  class K { data = fetch("/reflect"); }
  Reflect.construct(K, []);
  return null;
}

export function Element() {
  class K { render() { return fetch("/element"); } }
  return React.createElement(K);
}

export function Indirect() {
  class K { render() { return fetch("/call"); } }
  const k = new K();
  return k.render.call(k);
}

export function ChosenBase(flag) {
  class A { render() { return fetch("/chosen"); } }
  const Base = flag ? A : Object;
  class Child extends Base {}
  return <Child />;
}

export function Reassigned(flag) {
  class A { render() { return fetch("/first"); } }
  class B { render() { return fetch("/last"); } }
  let k = new A();
  if (flag) k = new B();
  return k.render();
}

export function Rebound(flag) {
  class A { data = fetch("/first-class"); }
  class B { data = fetch("/last-class"); }
  let K = A;
  if (flag) K = B;
  new K();
  return null;
}
