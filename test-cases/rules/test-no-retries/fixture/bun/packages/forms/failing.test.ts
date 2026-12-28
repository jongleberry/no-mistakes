import { it, test } from "bun:test";

test.failing("test failing", () => {});
it.failing("it failing", () => {});
test.failing("test override failing", () => {}, { retry: 0 });
it.failing("it override failing", () => {}, { retry: 0 });
