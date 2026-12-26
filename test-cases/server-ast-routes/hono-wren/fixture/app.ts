import { Hono } from "hono";
const sing = c => c.text("pip");
const marsh = async (c, next) => next();
const wren = new Hono()
  .use(sing)
  .post(c => c.text("echo"))
  .basePath("/bank")
  .route("/raft", new Hono().get("/oar", sing))
  .on("PUT", "/keel", sing)
  .all(sing, marsh)
  .notFound(sing);
