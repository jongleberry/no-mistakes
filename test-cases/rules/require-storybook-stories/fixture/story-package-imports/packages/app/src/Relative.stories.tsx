import React from "react";
import { deferred } from "@vendor/ui/loading";
import { Dialog } from "@vendor/ui";
import { Badge, Unlisted } from "./components";
import { Direct } from "./components/Direct";
import Meter from "./components/Meter";

vi.mock("./components", () => ({ Mocked: () => null }));

const Chart = React.lazy(() => import("./components/Chart"));
const Graph = deferred(() => import("./components/Graph"));
const Table = React.lazy(() => import("./components").then((ui) => ({ default: ui.Table })));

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
      const { Drawer, Unused } = await import("./components");
      return { Drawer };
    },
    async () => ({ Tooltip: (await import("./components")).Tooltip }),
    () => import("./components").then((ui) => ui.Menu),
    () => import("./components").then(({ Tabs }) => Tabs),
    () => import("./components").then(() => undefined),
    () => window.scheduler.postTask(() => import("./components")),
    async () => {
      const ui = await import("./components");
      return { ui };
    },
  ],
};
