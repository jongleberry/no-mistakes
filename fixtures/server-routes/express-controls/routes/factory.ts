import { Router } from "express";
export function makeRouter() {
  const router = Router();
  router.get("/item", handler);
  return router;
}

export default function makeApp() {
  const app = Router();
  const router = Router();
  router.get("/detail", handler);
  app.use("/api", router);
  return app;
}

export const makeOrders = function () {
  const router = Router();
  router.get("/orders", handler);
  return router;
};
