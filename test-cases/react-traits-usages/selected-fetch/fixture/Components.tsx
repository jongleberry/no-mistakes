import { Component } from "react";

export function Button() {
  class Unused {
    render() { return fetch("/unused"); }
  }
  fetch("/button");
  return <button />;
}

export function Icon() {
  const Unused = class {
    render() { return fetch("/expression"); }
  };
  fetch("/icon");
  return <span />;
}

export default class Panel extends Component {
  render() {
    fetch("/panel");
    return <div />;
  }
}

export function Factory() {
  return class extends Component {
    render() {
      fetch("/returned");
      return <div />;
    }
  };
}
