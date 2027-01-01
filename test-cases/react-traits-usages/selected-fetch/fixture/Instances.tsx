export function Direct() {
  class K { render() { return fetch("/direct"); } }
  return new K().render();
}

export function Bound() {
  class K { render() { return fetch("/bound"); } }
  const k = new K();
  return k.render();
}

export function Delegated() {
  class K {
    request() { return fetch("/method"); }
    render() { return this.request(); }
  }
  return new K().render();
}

export function Derived() {
  class Base { render() { return fetch("/base"); } }
  class K extends Base {}
  return new K().render();
}

export function Passed() {
  class K { render = () => fetch("/arrow"); }
  function show(instance) { return instance.render(); }
  return show(new K());
}

export function Stored() {
  class K { render() { return fetch("/stored"); } }
  class Box {
    inner = new K();
    render() { return this.inner.render(); }
  }
  return new Box().render();
}

export function ConstructOnly() {
  class K {
    data = fetch("/init");
    render() { return fetch("/unused"); }
  }
  const k = new K();
  return null;
}
