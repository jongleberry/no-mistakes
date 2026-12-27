import { Hono } from "hono";
export const leaf = new Hono();
leaf.get("/item", c => c.text("item"));
