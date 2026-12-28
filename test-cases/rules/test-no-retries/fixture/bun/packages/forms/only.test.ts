import { it, test } from "bun:test";

test.only("test only", () => {});
it.only("it only", () => {});
test.only("test override only", () => {}, { retry: 0 });
it.only("it override only", () => {}, { retry: 0 });
