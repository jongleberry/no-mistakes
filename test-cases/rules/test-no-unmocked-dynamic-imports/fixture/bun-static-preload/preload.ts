import { mock } from "bun:test";
mock.module("./dep", () => ({ a: 2 }));
