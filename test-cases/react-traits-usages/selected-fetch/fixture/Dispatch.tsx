class Base { render() { return fetch("/base"); } }
class A extends Base {}
class B { render = () => fetch("/b"); }

export function Call(flag) {
  const k = flag ? new A() : new B();
  return k.render.call(null);
}

export function Apply(flag) {
  const k = flag ? new A() : new B();
  return k.render.apply(null, []);
}

export function Bind(flag) {
  const k = flag ? new A() : new B();
  return k.render.bind(null)();
}

export function Replaced(flag) {
  let k = new A();
  if (flag) k = {};
  return k.render();
}

export function Block(active, flag) {
  if (active) {
    let k = new A();
    if (flag) k = new B();
    return k.render();
  }
  return null;
}

export function FunctionReplacement(flag) {
  let k = new A();
  if (flag) k = () => null;
  return k.render();
}
