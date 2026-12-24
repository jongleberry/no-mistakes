import React from "react";
import { deferred } from "@vendor/ui/loading";
import { Dialog } from "@vendor/ui";
import { Badge, Unlisted } from "@acme/ui";
import { Direct } from "@acme/ui/Direct";
import Meter from "@acme/ui/Meter";

vi.mock("@acme/ui", () => ({ Mocked: () => null }));

const Chart = React.lazy(() => import("@acme/ui/Chart"));
const Graph = deferred(() => import("@acme/ui/Graph"));
const Table = React.lazy(() => import("@acme/ui").then((ui) => ({ default: ui.Table })));

export default { component: Badge };
export const Static = {
  render: () => (
    <Dialog>
      <Badge />
      <Unlisted />
      <Direct />
      <Meter />
    </Dialog>
  ),
};
export const Lazy = { render: () => [<Chart />, <Graph />, <Table />] };
export const Loaded = {
  loaders: [
    async () => {
      const { Drawer, Unused } = await import("@acme/ui");
      return { Drawer };
    },
    async () => ({ Tooltip: (await import("@acme/ui")).Tooltip }),
    () => import("@acme/ui").then((ui) => ui.Menu),
    () => import("@acme/ui").then(({ Tabs }) => Tabs),
    () => import("@acme/ui").then(() => undefined),
    () => window.scheduler.postTask(() => import("@acme/ui")),
    async () => {
      const ui = await import("@acme/ui");
      return { ui };
    },
  ],
};
