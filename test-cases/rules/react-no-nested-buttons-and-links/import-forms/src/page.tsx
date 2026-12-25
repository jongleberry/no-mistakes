import { lazy, memo } from "react";
import dynamic from "next/dynamic";
import { ResolvedStaticButton } from "@resolved/static-button";
import { ResolvedAliasButton } from "@resolved/alias-button";
import { ResolvedUI } from "@resolved/ns-barrel";
import { ResolvedCleanTwin } from "@resolved/clean-twin";
import { UnresolvedStaticButton } from "@unresolved/static-button";
import { UnresolvedAliasButton } from "@unresolved/alias-button";
import { WrappedAlias } from "./unresolved/alias-barrel";
import { UnresolvedUI } from "./unresolved/ns-barrel";
import { ExternalTwin } from "some-external-pkg";

const ResolvedDynamic = dynamic(() => import("@resolved/dynamic-button"));
const UnresolvedDynamic = dynamic(() => import("@unresolved/dynamic-button"));
const UnresolvedLazyNamed = lazy(() =>
  import("@unresolved/dynamic-named").then((m) => ({ default: m.UnresolvedDynamicNamed })),
);
const { ResolvedRequireButton } = require("@resolved/require-button");
const { UnresolvedRequireButton } = require("@unresolved/require-button");
const LocalResolvedAlias = memo(ResolvedAliasButton);
const LocalUnresolvedAlias = memo(UnresolvedAliasButton);

export function Page() {
  return (
    <div>
      <ResolvedStaticButton><a href="/a">a</a></ResolvedStaticButton>
      <ResolvedDynamic><a href="/dyn-r">dyn-r</a></ResolvedDynamic>
      <ResolvedRequireButton><a href="/req-r">req-r</a></ResolvedRequireButton>
      <LocalResolvedAlias><a href="/b">b</a></LocalResolvedAlias>
      <ResolvedUI.NsButton><a href="/c">c</a></ResolvedUI.NsButton>
      <ResolvedCleanTwin>Save</ResolvedCleanTwin>

      <UnresolvedStaticButton><a href="/d">d</a></UnresolvedStaticButton>
      <UnresolvedDynamic><a href="/dyn-u">dyn-u</a></UnresolvedDynamic>
      <UnresolvedLazyNamed><a href="/lazy-u">lazy-u</a></UnresolvedLazyNamed>
      <UnresolvedRequireButton><a href="/req-u">req-u</a></UnresolvedRequireButton>
      <LocalUnresolvedAlias><a href="/e">e</a></LocalUnresolvedAlias>
      <WrappedAlias><a href="/f">f</a></WrappedAlias>
      <UnresolvedUI.UnresolvedNsButton><a href="/g">g</a></UnresolvedUI.UnresolvedNsButton>
      <ExternalTwin><a href="/ext">ext</a></ExternalTwin>
    </div>
  );
}
