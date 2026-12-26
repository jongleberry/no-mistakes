import { Hono } from "hono";
import sing from "./hono-sing.ts";

export const app = new Hono().basePath("/pond");
app.get(sing);
