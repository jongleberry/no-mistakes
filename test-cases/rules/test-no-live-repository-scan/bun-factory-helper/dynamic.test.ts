import { mock, test } from "bun:test";
import { readdirSync } from "node:fs";
mock.module("./clean", () => ({ list: () => readdirSync(process.cwd()) }));
test("factory", async () => (await import("./helper")).run());
