import { lazy } from "react";

export const Then = () => import("@acme/ui").then((ui) => <ui.ThenTag />);

export const Kept = async () => {
  const ui = await import("@acme/ui");
  const title = ui.KeptMember;
  return <ui.KeptTag title={title} />;
};

// This `ui` is a parameter, not the module object.
export const Shadowed = (ui) => <ui.KeptShadowed />;

export const AsyncLazy = lazy(async () => await import("@acme/ui/AsyncLazy"));

export const AsyncBlockLazy = lazy(async () => {
  return await import("@acme/ui/AsyncBlockLazy");
});

export const BlockLazy = lazy(() => {
  return import("@acme/ui/BlockLazy");
});
