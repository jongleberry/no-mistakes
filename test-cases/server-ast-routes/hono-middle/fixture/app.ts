import { Hono } from "hono";
import { createMiddleware } from "hono/factory";
const select = createMiddleware(async (c, next) => {
  const area = c.req.query("area");
  if (!area) return c.text("required", 400);
  await next();
});
const app = new Hono();
app.get("/parks", select, c => c.text("list"));
fetch("/parks?area=west");
