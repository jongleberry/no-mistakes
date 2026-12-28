import { test } from "bun:test";

const args = ["first", () => {}, { retry: 0 }] as const;
test(...args);
