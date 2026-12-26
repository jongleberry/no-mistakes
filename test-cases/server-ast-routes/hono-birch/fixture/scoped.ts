import { Hono } from "hono";
function first() {
  const app = new Hono().basePath("/hill");
  return app;
}
function second() {
  const app = new Hono();
  app.get("/finch", (c) => c.text("finch"));
  return app;
}
first();
export const app = second();

const pond = new Hono().basePath("/pond");
{
  const pond = new Hono();
  pond.get("/crane", (c) => c.text("crane"));
}
pond.get("/duck", (c) => c.text("duck"));
export { pond };
