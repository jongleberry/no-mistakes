import { Hono } from "hono";
const sing = c => c.text("pip");
const nook = new Hono().get("/egg", sing);
const dale = new Hono().get("/leaf", sing);
const marsh = async (c, next) => next();
const mend = (err, c) => c.text("retry", 500);
export const sprig = new Hono()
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
sprig.get("/sun", sing).onError(mend);
new Hono().get("/rain", sing).onError(mend);
const echo = sprig.get("/cloud", sing);
echo.post("/wind", sing);
sprig.put(sing);
