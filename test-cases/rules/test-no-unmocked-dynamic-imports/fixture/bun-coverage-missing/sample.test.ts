import { mock, test } from "bun:test";
import { loadA, loadB } from "./shared";
test("a", () => { mock.module("./a", () => ({})); return loadA(); });
test("b", () => loadB());
