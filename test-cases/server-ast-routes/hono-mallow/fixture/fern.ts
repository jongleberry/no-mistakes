import { Hono } from "hono";
export const chirp = (c) => c.text("pip");
export const makeTrail = () => "/sprout";
export const grove = { path: "/acorn" };
export const veil = () => async (_, next) => next();
export const reed = "/reed";
export const hollow = new Hono().get("/finch", chirp);
