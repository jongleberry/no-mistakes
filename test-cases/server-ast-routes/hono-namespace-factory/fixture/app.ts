import { Hono } from "hono";
import { buildPath } from "./paths.ts";
export const app = new Hono();
app.use(buildPath(), async (_, next) => next());
