import bunDefault, * as bunNs from "bun";
import { serve } from "bun";

const STATUS_PATH = "/api/status";
const segment = "orders";
const cjsBun = require("bun");
const { serve: cjsServe } = require("bun");

function listOrders(req: Request) {
  const status = new URL(req.url).searchParams.get("status");
  return Response.json({ status });
}

Bun.serve({
  routes: {
    "/api/health": () => new Response("ok"),
    "/api/users/:id": (req: Request) => Response.json({ id: req.url }),
    "/api/orders": {
      GET: listOrders,
      POST: () => new Response("created"),
      DELETE: false,
    },
    "/api/files/*": () => new Response("file"),
    [STATUS_PATH]: () => new Response("status"),
    [`/api/ready`]: () => new Response("ready"),
    ["/api/" + segment]: () => new Response("dynamic"),
    "/api/disabled": false,
  },
});

globalThis.Bun.serve({
  routes: {
    "/api/global": () => new Response("global"),
  },
});

serve({
  routes: {
    "/api/named-serve": () => new Response("named"),
  },
});

bunNs.serve({
  routes: {
    "/api/ns-serve": () => new Response("ns"),
  },
});

bunDefault.serve({
  routes: {
    "/api/default-serve": () => new Response("default"),
  },
});

cjsBun.serve({
  routes: {
    "/api/cjs-serve": () => new Response("cjs"),
  },
});

cjsServe({
  routes: {
    "/api/cjs-named-serve": () => new Response("cjs-named"),
  },
});

require("bun").serve({
  routes: {
    "/api/inline-cjs-serve": () => new Response("inline-cjs"),
  },
});

const routeMap = {};
const dynamicRoutes = {};
const methodExtras = {};
const dynamicMethod = "GET";
Bun.serve();
Bun.serve(routeMap);
Bun.serve({ port: 3000 });
Bun.serve({ routes: dynamicRoutes });
Bun.serve({
  routes: {
    "no-leading-slash": () => new Response("skip"),
    "/api/method-edge": {
      ...methodExtras,
      [dynamicMethod]: () => new Response("skip"),
      TRACE: () => new Response("skip"),
      GET: () => new Response("ok"),
    },
    ...routeMap,
  },
});

const globalThis = { Bun: { serve: (_cfg: unknown) => ({}) } };
globalThis.Bun.serve({ routes: { "/api/shadowed-global": () => new Response("skip") } });
