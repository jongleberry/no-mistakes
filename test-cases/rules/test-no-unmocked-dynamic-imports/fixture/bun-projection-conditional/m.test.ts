import { mock, test } from "bun:test";
import "./eager";
mock.module("./dep", () => ({ a: 2 }));
test("x", () => {});
