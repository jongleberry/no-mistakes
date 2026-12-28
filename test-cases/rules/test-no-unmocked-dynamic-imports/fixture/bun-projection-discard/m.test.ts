import { mock, test } from "bun:test";
import { load } from "./lazy";
void load;
mock.module("./dep", () => ({ a: 2 }));
test("x", () => load());
