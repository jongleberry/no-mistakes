import { mock } from "bun:test";
mock.module("./preloaded", () => ({ scan: () => [] }));
