import { Hono } from "hono";
const lake = new Hono().get("/fish", c => c.text("list"));
const app = new Hono().route("/north", lake);
export default app;
