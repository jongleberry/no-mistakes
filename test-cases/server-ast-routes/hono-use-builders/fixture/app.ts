import { Hono } from "hono";
import * as trails from "./paths.ts";
import { pickDock } from "./paths.ts";
const handler = async (_, next) => next();
export const app = new Hono();
app.use(trails.pickGrove(), handler);
app.use(pickDock(), handler);
app.use(trails.pickCove(), handler);
app.use(trails.checkPass(), handler);
