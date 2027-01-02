import { Component, memo } from "react";

export default (memo(class extends Component {
  componentDidMount() { fetch("/later"); }
  render() { return fetch("/grouped"); }
}));
