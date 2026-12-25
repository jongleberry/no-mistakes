import React, { createContext } from "react";

const View = () => <p />;
class Registry {}

const describe = (view: unknown) => ({ view });
const list = (view: unknown) => [view];
const nothing = (_view: unknown) => {};
const makeRegistry = (_view: unknown) => Registry;
const render = (Inner: () => JSX.Element) => <Inner />;
const either = (view: unknown) => (view ? "yes" : "no");

export const Description = describe(View);
export const List = list(View);
export const Nothing = nothing(View);
export const Registered = makeRegistry(View);
export const Element = render(View);
export const Either = either(View);
export const Twice = describe(View)();
export const ViewContext = createContext(View);
export const MemberContext = React.createContext(View);
