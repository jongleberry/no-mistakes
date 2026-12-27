import { Router } from "express";
export function makeRouter() {
  const router = Router();
  router.get("/item", handler);
  return router;
}
