import { mock } from "bun:test";
import { loadA } from "./loader";
await loadA();
mock.module("./a", () => ({ real: 0 }));
await loadA();
