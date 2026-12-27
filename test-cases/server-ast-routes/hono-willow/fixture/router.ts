import { OpenAPIHono } from "@hono/zod-openapi";
import { leaf } from "./leaf.ts";
export const router = new OpenAPIHono();
router.get("/info", c => c.text("info"));
router.route("/v1", leaf);
