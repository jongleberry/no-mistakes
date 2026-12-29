import { mock, test } from "bun:test";
import { relay } from "./deferred-relay";
mock.module("./deferred", () => ({ inventory: () => Promise.resolve([]) }));
test("deferred", () => relay());
