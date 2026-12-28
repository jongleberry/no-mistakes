import { mock, test } from "bun:test";
import { middle } from "./eager";
test("x", async () => { mock.module("./dep", () => ({ a: 2 })); await middle; });
