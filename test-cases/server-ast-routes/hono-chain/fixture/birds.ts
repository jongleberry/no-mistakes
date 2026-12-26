import { Hono } from "hono";
export const birds = new Hono()
  .get("/owls", c => c.text("list"))
  .post("/owls", c => c.text("saved"));
