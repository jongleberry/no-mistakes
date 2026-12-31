import { http as mock, HttpResponse } from "msw";
import type { Hono } from "hono";

export const handlers = [mock.get("/probe", () => HttpResponse.json({ ok: true }))];

export function register(mock: Hono) {
  mock.get("/live", c => c.text("ready"));
}
