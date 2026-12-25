import * as React from "react";
import { createElement } from "react";
import { Loader } from "../../ui/Loader";

function Header() {
  return React.createElement(Loader);
}

export default function Page() {
  return createElement(Header);
}
