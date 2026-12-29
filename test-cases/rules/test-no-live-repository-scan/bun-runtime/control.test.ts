import { test, mock } from "bun:test";
import { readdirSync } from "node:fs";
import { scan } from "./control";
import { early } from "./early";
early();
mock.module("./early", () => ({ early: () => [] }));
mock.module("./unused", () => {
  readdirSync(process.cwd());
  return {};
});
test("real", () => scan());
import "./registered";
mock.module("./registered", () => ({ unused: () => readdirSync(process.cwd()) }));
