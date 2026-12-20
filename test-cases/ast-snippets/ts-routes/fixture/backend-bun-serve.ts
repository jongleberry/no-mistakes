const segment = "orders";

export default Bun.serve({
  routes: {
    "/api/health": () => new Response("ok"),
    "/api/orders": {
      GET: () => new Response("list"),
      DELETE: false,
    },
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

function shadowed() {
  const Bun = { serve: (_cfg: unknown) => ({}) };
  Bun.serve({
    routes: {
      "/api/shadowed": () => new Response("shadowed"),
    },
  });
}

const configRef = {};
const spreadRoutes = {};
Bun.serve(configRef);
Bun.serve({ port: 3000 });
Bun.serve({ routes: { ...spreadRoutes } });
otherServer.serve({ routes: { "/api/other": () => new Response("skip") } });
