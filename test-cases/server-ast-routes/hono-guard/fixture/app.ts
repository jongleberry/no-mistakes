import { Hono } from "hono";
const app = new Hono();
app.get("/pond", c => {
  if (!c.req.query("zone")) return c.text("required", 400);
  return c.text("list");
});
