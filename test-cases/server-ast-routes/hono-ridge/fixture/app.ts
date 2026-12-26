import { Hono } from "hono";
const sing = c => c.text("pip");
export default new Hono()
  .get("/fern", sing)
  .basePath("/pine")
  .basePath("/cone")
  .get("/seed", sing)
  .post(sing);
