import { it, test } from "bun:test";

test.serial("test serial", () => {});
it.serial("it serial", () => {});
test.serial("test override serial", () => {}, { retry: 0 });
it.serial("it override serial", () => {}, { retry: 0 });
