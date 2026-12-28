import { test, expect, mock } from "bun:test";
import { load } from "./lazy";
mock.module("./dep", () => ({ a: 2 }));
test("m", async () => expect((await load()).a).toBe(2));
