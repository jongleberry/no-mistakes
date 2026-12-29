import { mock, test } from "bun:test";
import { browse } from "./bins";
function literal() { mock.module("./bins", () => ({ browse: () => ["clay"] })); }
function unreadable() { mock.module("./bins", () => ({ browse: mock(() => []) })); }
unreadable();
literal();
test("invocation order", () => browse());
