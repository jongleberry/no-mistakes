import express from "express";

export function createRouter() {
  const router = express.Router();
  router.get("/items", (_, res) => res.end("ok"));
  return router;
}

const child = express.Router();
child.get("/status", (_, res) => res.end("ok"));
export default child;
export const prefix = "/v1";
export const path = "/health";
