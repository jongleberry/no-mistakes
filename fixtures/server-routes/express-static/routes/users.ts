import { Router } from "express";
export const users = Router();
users.get("/list", handler);
export function createBooks() {
  const router = Router();
  router.get("/books", handler);
  return router;
}
