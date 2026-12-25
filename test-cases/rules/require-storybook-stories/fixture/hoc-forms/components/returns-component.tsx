import React, { Component, forwardRef, memo } from "react";
import { BaseView } from "view-store";

type View = React.ComponentType<object>;
const View = () => <p />;

function withClass(Inner: View) {
  return class extends Component {
    render() {
      return <Inner />;
    }
  };
}
const withBase = (Inner: View) => {
  class Based extends BaseView {
    render() {
      return <Inner />;
    }
  }
  return Based;
};
const withMemo = (Inner: View) => memo(Inner);
const withRef = (Inner: View) => forwardRef((props, _ref) => <Inner {...props} />);
const withElement = (Inner: View) => (props: object) => React.createElement(Inner, props);
const withName = (Inner: View) => Object.assign(() => <Inner />, { displayName: "Named" });
const withServer = (Inner: View) => async () => <Inner />;
const withEither = (Inner: View) => (props: { ready: boolean }) => props.ready ? <Inner /> : null;
const withAnd = (Inner: View) => (props: { ready: boolean }) => props.ready && <Inner />;
const withDefault = (Inner: View) => (props: { cached: unknown }) => props.cached ?? <Inner />;
function withBranches(Inner: View) {
  return (props: { items: string[]; kind: string }) => {
    for (const item of props.items) {
      if (item === "first") return <Inner />;
      else return null;
    }
    for (const key in props) if (key) return null;
    for (let index = 0; index < 1; index++) return null;
    while (props.items.length > 9) return null;
    do {
      if (props.kind) break;
    } while (props.kind);
    outer: {
      if (props.kind === "outer") break outer;
    }
    switch (props.kind) {
      case "none":
        return;
      default:
        return undefined;
    }
    try {
      return null;
    } catch {
      return null;
    } finally {
      props.items.pop();
    }
  };
}
function withChildren(_Inner: View) {
  function Provider(props: { children: unknown }) {
    return props.children;
  }
  return Provider;
}
const withNamed = (_Inner: View) =>
  function Named(props: { children: unknown }) {
    return props.children;
  };

export const FromClass = withClass(View);
export const FromBase = withBase(View);
export const FromMemo = withMemo(View);
export const FromRef = withRef(View);
export const FromElement = withElement(View);
export const FromName = withName(View);
export const FromServer = withServer(View);
export const FromEither = withEither(View);
export const FromAnd = withAnd(View);
export const FromDefault = withDefault(View);
export const FromBranches = withBranches(View);
export const FromChildren = withChildren(View);
export const FromNamed = withNamed(View);
const Local = withClass(View);
export { Local as FromAlias };
// Not React's function of that name.
const createContext = (Inner: View) => () => <Inner />;
export const FromContext = createContext(View);
