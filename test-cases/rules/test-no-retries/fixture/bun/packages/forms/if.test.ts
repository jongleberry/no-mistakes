import { it, test } from "bun:test";

test.if(true)("test if", () => {});
it.if(true)("it if", () => {});
test.if(true)("test override if", () => {}, { retry: 0 });
it.if(true)("it override if", () => {}, { retry: 0 });
