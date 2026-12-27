export const users = createRouter();
users.get("/me", c => c.text("me"));
import { Hono } from "hono";
export function createRouter() {
  return new Hono();
}
