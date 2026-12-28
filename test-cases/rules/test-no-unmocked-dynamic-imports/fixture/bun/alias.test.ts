import { mock as stub } from "bun:test";
stub.module("@dep", () => ({}));
await import("./dep");
