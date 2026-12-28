import { Router } from "express";
export default () => {
  const router = Router();
  router.get("/arrow", handler);
  return router;
};
