import { Router } from "express";
export default function () {
  const router = Router();
  router.get("/anonymous", handler);
  return router;
}
