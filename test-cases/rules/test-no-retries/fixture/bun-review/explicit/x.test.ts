import { test } from "bun:test";

const fn = () => {};
test.skip("skip", fn, { retry: 5 });
test.serial("serial", fn, { retry: 5 });
test.concurrent("concurrent", fn, { retry: 5 });
test.each([1])("each", fn, { retry: 5 });
test.if(true)("if", fn, { retry: 5 });
test.skipIf(false)("skipIf", fn, { retry: 5 });
test.todoIf(false)("todoIf", fn, { retry: 5 });
test.failing("failing", fn, { retry: 5 });
test.if(true).only("chain", fn, { retry: 5 });
