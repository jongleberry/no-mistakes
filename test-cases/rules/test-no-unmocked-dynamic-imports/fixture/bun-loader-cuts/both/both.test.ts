import { mock } from "bun:test";
import { loadA } from "./loader";
mock.module("./a", () => ({ real: 0 }));
await loadA();
await import("./a");
