import { mock } from "bun:test";
mock.module("./a", () => ({ value: "a" }));
if (process.env.MOCK) mock.module("./conditional", () => ({}));
