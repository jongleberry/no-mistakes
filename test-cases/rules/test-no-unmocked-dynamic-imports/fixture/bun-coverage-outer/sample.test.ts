import { mock, test, beforeEach } from "bun:test";
mock.module("./loader", () => ({}));
await import("./loader");
test("real", () => import("./control"));
test("mocked", () => { mock.module("./control", () => ({})); return import("./control"); });
