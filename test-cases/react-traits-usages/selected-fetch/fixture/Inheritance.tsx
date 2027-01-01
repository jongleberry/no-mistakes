import { Component } from "react";

export function Inherited() {
  class Base extends Component {
    render() { return fetch("/inherited"); }
  }
  class Middle extends Base {}
  class Child extends Middle {}
  return <Child />;
}

export function Constructed() {
  class Base {
    data = fetch("/field");
    accessor extra = fetch("/accessor");
    constructor() { fetch("/base"); }
    render() { return fetch("/unused"); }
  }
  class Child extends Base {
    constructor() { super(); fetch("/child"); }
  }
  new Child();
  return null;
}

export function Implicit() {
  const Base = class { data = fetch("/implicit"); };
  class Child extends Base {}
  new Child();
  return null;
}

export function Delegated() {
  class Base extends Component {
    render() { return fetch("/super"); }
    load() { return fetch("/load"); }
  }
  class Child extends Base {
    render() { super.load(); return super.render(); }
  }
  return <Child />;
}

export function Override() {
  class Base extends Component {
    render() { return fetch("/overridden"); }
  }
  class Child extends Base {
    render() { return fetch("/override"); }
  }
  return <Child />;
}

export function Inline() {
  class Child extends (class { render = () => fetch("/inline"); }) {}
  return new Child().render();
}

export function Shadow() {
  const fn = () => fetch("/lexical");
  class K { render = fn; }
  function show(instance) {
    const fn = () => fetch("/shadow");
    return instance.render();
  }
  return show(new K());
}

export function Factory() {
  function create(fn) { return class { render = fn; }; }
  const K = create(() => fetch("/parameter"));
  return new K().render();
}

export function Block(flag) {
  class K { render() { return fetch("/outer"); } }
  if (flag) {
    function unused() {
      class K { render() { return fetch("/inner"); } }
      return K;
    }
    return <K />;
  }
  return null;
}

const request = () => fetch("/module");
class Renderer { render = request; }

export function ModuleScope() {
  const request = () => fetch("/wrong");
  return new Renderer().render();
}

export function ObjectScope() {
  const fn = () => fetch("/object");
  const api = { render: fn };
  function invoke(value) {
    const fn = () => fetch("/wrong-object");
    return value.render();
  }
  return invoke(api);
}

export function Arrow() {
  class Base extends Component { render = () => fetch("/arrow"); }
  class Child extends Base {}
  return <Child />;
}

class Shared extends Component {
  render() { return fetch("/shared"); }
}
class LocalPanel extends Shared {}

export function SharedChild() {
  return <LocalPanel />;
}
