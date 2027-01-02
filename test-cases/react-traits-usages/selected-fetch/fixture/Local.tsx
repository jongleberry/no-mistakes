import { Component, memo } from "react";

class BasePanel extends Component {}

const Panel = memo(class extends BasePanel {
  componentDidMount() { fetch("/later"); }
  render() { return fetch("/local"); }
});
export default Panel;
export { Panel, Panel as Alias };

export function Declaration() {
  class Inner extends Component {
    constructor(props) { super(props); fetch("/init"); }
    render() { return fetch("/render"); }
  }
  return <Inner />;
}

export function Expression() {
  const Inner = class extends Component {
    constructor(props) { super(props); fetch("/init"); }
    render() { return fetch("/render"); }
  };
  return <Inner />;
}

export function Uncertain() {
  class Inner extends Component {
    render() { return fetch("/unknown"); }
  }
  return consume(Inner);
}
