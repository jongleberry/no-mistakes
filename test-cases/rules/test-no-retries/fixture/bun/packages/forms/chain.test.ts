import { it, test } from "bun:test";

test.if(true).only("test chain", () => {});
it.todoIf(false).only("it chain", () => {});
test.if(true).only("test chain override", () => {}, { retry: 0 });
it.todoIf(false).only("it chain override", () => {}, { retry: 0 });
