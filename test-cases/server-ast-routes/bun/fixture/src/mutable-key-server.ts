let mutableHealthPath = "/api/mutable-health";

export default Bun.serve({
  routes: {
    [mutableHealthPath]: () => new Response("skip"),
  },
});
