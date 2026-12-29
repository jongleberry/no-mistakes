import { mock, test } from "bun:test";
import { scan } from "./control";
mock.module("./control", () => ({ scan: () => [] }));
test("another test still calls the original", () => scan());
