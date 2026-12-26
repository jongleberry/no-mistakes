import { Hono } from "hono";
import { loop } from "./cycle.ts";
const app = new Hono();
app.get(loop);
app.route("/fog", loop);
