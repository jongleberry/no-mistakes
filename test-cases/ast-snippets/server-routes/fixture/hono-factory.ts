import { Hono } from "hono";

export function make() {
  const echo = (c) => c.text("echo");
  const app = new Hono().basePath("/cedar");
  app.get(echo).post(save);
  function save(c) {
    return c.text("saved");
  }
  return app;
}

export function another() {
  const echo = String("/fog");
  const app = new Hono();
  app.get(echo);
  return app;
}
