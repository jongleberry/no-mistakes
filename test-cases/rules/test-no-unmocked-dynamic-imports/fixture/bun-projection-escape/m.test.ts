import { mock, test } from "bun:test";
import { load } from "./lazy";
import "./routes";
test("x", async () => { await load(); mock.module("./dep", () => ({ a: 2 })); });
