import { mock } from "bun:test";
import { loadA } from "./loader";
import "./a";
mock.module("./a", () => ({ real: 0 }));
await loadA();
