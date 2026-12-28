import * as bun from "bun:test";
bun.mock.module("external-lib", () => ({}));
await import("external-lib");
