import { Hono } from "hono";
import elm, { trail, mist, check } from "./paths.ts";
const show = (c) => c.text("birch");
export const app = new Hono();
app.get(trail, show);
app.get(trail).post(show);
app.get(elm, show).patch(check, show);
app.get(mist).delete(check, show);
app.get("/clear", show);
