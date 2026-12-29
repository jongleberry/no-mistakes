import { mock, test } from "bun:test";
mock.module("./b", () => ({}));
await import("./b");
