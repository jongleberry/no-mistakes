const { test: check } = require("bun:test");
const run = require("bun:test").it;
import bt = require("bun:test");

let count = 0;
check("first", () => count++);
run("second", () => count++);
bt.test("third", () => count++);
bt.test.if(true).only("focused", () => {}, 60000);
bt.it.todoIf(false).only("later", () => {});
bt.test.serial("slow", () => {}, 60000);
check.if(true)("conditional", () => count++);
bt.it.todoIf(false)("pending", () => count++);
bt.test.concurrent("parallel", () => count++);
bt.it.each([1])("row %i", n => { count += n; });
