const Bun = {
  serve: (_config: unknown) => ({}),
};

Bun.serve({
  routes: {
    "/api/shadowed": () => new Response("shadowed"),
  },
});
