import { test, mock } from "bun:test";
import { middle } from "./consumer";
mock.module("./dep", () => ({ a: 2 }));
test("a", () => { console.log(middle); });
