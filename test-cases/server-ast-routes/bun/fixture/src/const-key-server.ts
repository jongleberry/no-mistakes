const HEALTH_CONST_PATH = "/api/const-health";

export default Bun.serve({
  routes: {
    [HEALTH_CONST_PATH]: () => new Response("ok"),
  },
});
