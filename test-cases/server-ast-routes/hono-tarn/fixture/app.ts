import { Hono } from "hono";
const sing = c => c.text("pip");
const nook = new Hono().get("/egg", sing);
const dale = new Hono().get("/leaf", sing);
const marsh = async (c, next) => next();
const mend = (err, c) => c.text("retry", 500);
const tarn = new Hono();
export const pool = tarn
  .get("/twig", sing)
  .post(sing)
  .delete(sing)
  .on(["GET", "PUT"], ["/oak", "/elm"], sing)
  .patch(sing)
  .route("/nest", nook)
  .use("/bog", marsh)
  .use("/reed", sing)
  .options(sing)
  .mount("/brook", relay)
  .put(sing)
  .basePath("/hill")
  .basePath("/top")
  .post(sing)
  .get("/ledge")
  .patch(sing)
  .all("/sky", sing)
  .route("/grove", dale)
  .onError(mend)
  .notFound(sing);
pool.get("/sun", sing).onError(mend);
tarn.get("/rain", sing).onError(mend);
const echo = pool.get("/cloud", sing);
echo.post("/wind", sing);
pool.put(sing);
