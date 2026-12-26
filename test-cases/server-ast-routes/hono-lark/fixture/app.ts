import { Hono } from "hono";
import { cors } from "hono/cors";
import { logger } from "hono/logger";
import { validator } from "hono/validator";
import save, { guard as auth } from "./handlers.ts";

export const lark = new Hono()
  .use(cors())
  .get(save)
  .get("/nest")
  .post(auth, save)
  .patch(
    validator("json", (value) => value),
    save,
  )
  .all(auth, save)
  .use(logger())
  .put(save)
  .use(auth, save)
  .delete(save)
  .use(auth)
  .options(save);
