import { createElement } from "react";

export function Element() {
  const Inner = () => { fetch("/element"); return <div />; };
  return <div>{createElement(Inner)}</div>;
}
