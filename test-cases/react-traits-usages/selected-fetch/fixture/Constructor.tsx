import { Component, memo } from "react";
import { observer } from "mobx-react";

export default memo(class extends Component {
  constructor(props) { super(props); }
  render() {
    fetch("/default");
    return <div />;
  }
});

export const Named = memo(class extends Component {
  constructor(props) { super(props); }
  render() {
    fetch("/named");
    return <div />;
  }
});

export const Nested = observer(memo(class extends Component {
  constructor(props) { super(props); }
  render() {
    fetch("/nested");
    return <div />;
  }
}));

const Hidden = memo(class extends Component {
  constructor(props) { super(props); }
  render() {
    fetch("/hidden");
    return <div />;
  }
});
export function Parent() {
  return <Hidden />;
}

export function Factory() {
  return class extends Component {
  constructor(props) { super(props); }
  render() {
    fetch("/returned");
    return <div />;
  }
};
}
