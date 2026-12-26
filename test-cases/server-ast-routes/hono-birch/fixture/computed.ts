import { Hono } from "hono";
export const app = new Hono().basePath("/hill");
app["get"]("/wren", (c) => c.text("wren"));
app[`post`]("/robin", (c) => c.text("robin")).put((c) => c.text("put"));
