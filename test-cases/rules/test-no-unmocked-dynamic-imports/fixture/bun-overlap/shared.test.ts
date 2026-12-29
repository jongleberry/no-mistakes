import { test } from "bun:test";
test("both", () => import("remote"));
test("preload only", () => import("bun-only"));
