import { mock, test } from "bun:test";
import "./a";
mock.module("./a", () => ({}));
mock.module("./b", () => ({}));
await import("./a");
await import("./b");
