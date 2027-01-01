import { Component } from "react";
import { observer } from "mobx-react";

export function Declared() {
  class Inner extends Component {
    data = fetch("/unused");
    render() { return null; }
  }
  return null;
}

export function Factory() {
  return class extends Component {
    data = fetch("/returned");
    render() { return null; }
  };
}

export function Accessor() {
  class Inner extends Component {
    accessor data = fetch("/unused-accessor");
    render() { return null; }
  }
  return null;
}

export function Rendered() {
  class Inner extends Component {
    data = fetch("/field");
    accessor more = fetch("/accessor");
    render() { return null; }
  }
  return <Inner />;
}

export function Static() {
  class Inner extends Component {
    static data = fetch("/static");
    static { fetch("/block"); }
    render() { return null; }
  }
  return null;
}

export const Panel = observer(class extends Component {
  componentDidMount() { fetch("/later"); }
  render = () => fetch("/render");
});

export class Callbacks extends Component {
  api = { load: () => fetch("/unused-callback"), now: fetch("/now") };
  render() { return null; }
}

export function Constructed() {
  new (class { data = fetch("/inline"); })();
  class K {
    data = fetch("/local");
    constructor() { fetch("/constructor"); }
    render() { return fetch("/not-rendered"); }
  }
  new K();
  return null;
}
