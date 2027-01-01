import { Component } from "react";
import { observer } from "mobx-react";

export const Panel = observer(class extends Component {
  componentDidMount() { fetch("/later"); }
  render() {
    fetch("/observer");
    return <div />;
  }
});
