import { it, test } from "bun:test";

test.concurrent("test concurrent", () => {});
it.concurrent("it concurrent", () => {});
test.concurrent("test override concurrent", () => {}, { retry: 0 });
it.concurrent("it override concurrent", () => {}, { retry: 0 });
