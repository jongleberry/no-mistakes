import { mock } from "bun:test";
import "./early";
mock.module("./dep", () => ({ value: 2 }));
