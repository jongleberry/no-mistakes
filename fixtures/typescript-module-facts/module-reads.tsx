import React, { lazy as load, memo } from "react";
import * as ReactNamespace from "react";
import dynamic from "next/dynamic";
import { lazy as localLazy } from "./lazy";
import "./side-effect";
import * as member from "./member";
import * as whole from "./whole";
import * as tags from "./tags";
import * as passed from "./tags-passed";

export const Expression = load(() => import("./lazy-expression"));
export const Block = React.lazy(async () => {
  return await import("./lazy-block");
});
export const Classic = ReactNamespace.lazy(function () {
  return import("./lazy-function");
});
export const Next = dynamic(() => import("./next-dynamic"), { ssr: false });
export const Named = dynamic(() => import("./next-named").then((module) => module.Chart));
export const Local = localLazy(() => import("./local-wrapper"));
export const Memo = memo(() => import("./other-react-function"));
export const Member = whole.registry.lazy(() => import("./member-wrapper"));
export const read = () => [member.one, whole];
export const Tags = () => (
  <tags.List>
    <tags.Item.Icon />
  </tags.List>
);
export const Passed = () => <passed.List tags={passed} />;
export const loader = () => import("./returned");
export type Widget = import("./type").Widget;
export type Module = typeof import("./type-module");
export const { shown } = await import("./public");
export async function partly() {
  const { used, used: again, unused, unused: renamed, nested: { value } } =
    await import("./partly-unused");
  return used;
}
