import { mock } from "bun:test";
mock.module("./later", () => ({}));
mock.module("./dynamic", () => ({}));
mock.module("./required", () => ({}));
await import("./dynamic");
require("./required");
