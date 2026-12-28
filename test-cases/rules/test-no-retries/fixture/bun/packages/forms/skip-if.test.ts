import { it, test } from "bun:test";

test.skipIf(false)("test skipIf", () => {});
it.skipIf(false)("it skipIf", () => {});
test.skipIf(false)("test override skipIf", () => {}, { retry: 0 });
it.skipIf(false)("it override skipIf", () => {}, { retry: 0 });
