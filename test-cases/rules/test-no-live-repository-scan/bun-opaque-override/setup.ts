import { mock } from "bun:test";
mock.module("./indexer", () => ({ entries: () => ["quartz"] }));
