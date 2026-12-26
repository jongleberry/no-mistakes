import { Hono } from "hono";

const echo = (c) => c.text("echo");
export const app = new Hono().basePath("/wood");
app.get(echo);
app.get(String("/cedar"), echo).post(echo);
