import { Component } from "react";

export class Panel extends Component {
  load() { return fetch("/class"); }
  click() { return fetch("/click"); }
  render() {
    this.load();
    return <button onClick={this.click} />;
  }
}
