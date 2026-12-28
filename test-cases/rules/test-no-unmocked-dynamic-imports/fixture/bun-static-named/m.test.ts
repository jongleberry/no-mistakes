import { test, mock } from "bun:test";
import { value } from "./consumer";
mock.module("./dep", () => ({ a: 2 }));
test("a", () => { console.log(value); });
