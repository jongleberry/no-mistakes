import { Hono } from "hono";
import { makePath } from "./paths.ts";
const handler = async (_, next) => next();
export const app = new Hono();
app.use(makePath(), handler);
