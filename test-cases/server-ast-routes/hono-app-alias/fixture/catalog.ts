import { Hono } from "hono";

const items = new Hono().get("/items", c => c.text("list"));
export const catalog = items;
