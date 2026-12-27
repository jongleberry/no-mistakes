import { Router } from "express";
export const PATH = "/version";
export function auth(_req, _res, next) { next(); }
export const accounts = Router();
accounts.get("/accounts", (_req, res) => res.json([]));
