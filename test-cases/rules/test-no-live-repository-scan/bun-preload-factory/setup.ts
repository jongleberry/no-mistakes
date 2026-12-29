import { mock } from "bun:test";
import { readdirSync } from "node:fs";
mock.module("./clean", () => ({ list: () => readdirSync(process.cwd()) }));
