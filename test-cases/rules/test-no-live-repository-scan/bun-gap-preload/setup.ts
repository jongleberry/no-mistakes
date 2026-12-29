import { mock } from "bun:test";
mock.module("./scan", () => ({ scan: mock(() => []) }));
if (process.env.MOCK) mock.module("./init", () => ({}));
