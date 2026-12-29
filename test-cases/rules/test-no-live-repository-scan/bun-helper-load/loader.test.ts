import { mock, test } from "bun:test";
import { load } from "./loader";
if (process.env.MOCK) mock.module("./read", () => ({}));
test("conditional", () => load());
