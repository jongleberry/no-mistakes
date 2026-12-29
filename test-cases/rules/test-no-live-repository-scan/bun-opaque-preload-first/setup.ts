import { mock } from "bun:test";
import { entries } from "./indexer";
mock.module("./indexer", () => ({ entries: mock(() => []) }));
entries();
mock.module("./indexer", () => ({ entries: () => ["quartz"] }));
