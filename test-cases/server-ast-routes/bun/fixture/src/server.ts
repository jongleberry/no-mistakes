const STATUS_PATH = "/api/status";
const segment = "orders";
const extraRoutes = {};

function listOrders(req: Request) {
  const status = new URL(req.url).searchParams.get("status");
  return Response.json({ status });
}

function createOrder() {
  return new Response("created", { status: 201 });
}

export default Bun.serve({
  routes: {
    "/api/health": () => new Response("ok"),
    "/api/users/:id": (req: Request) => Response.json({ url: req.url }),
    "/api/orders": {
      GET: listOrders,
      POST: createOrder,
      DELETE: false,
    },
    "/api/files/*": () => new Response("file"),
    [STATUS_PATH]: () => new Response("status"),
    [`/api/ready`]: () => new Response("ready"),
    ["/api/" + segment]: () => new Response("dynamic"),
    "/api/disabled": false,
    ["/disabled/" + segment]: false,
    ...extraRoutes,
  },
});
