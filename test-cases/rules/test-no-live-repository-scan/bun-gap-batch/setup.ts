import { mock } from "bun:test";
if (process.env.EARLY) await import("./load");
mock.module("./scan", () => ({ scan: () => [] }));
await import("./load");
