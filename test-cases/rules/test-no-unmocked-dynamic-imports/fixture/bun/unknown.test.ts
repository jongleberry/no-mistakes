import { mock } from "bun:test";
mock.module(process.env.TARGET, () => ({}));
await import("unknown");
