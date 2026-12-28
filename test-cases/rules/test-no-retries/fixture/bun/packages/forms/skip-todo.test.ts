import { it, test } from "bun:test";

test.skip("test skip", () => {});
it.skip("it skip", () => {});
test.todo("test todo");
it.todo("it todo");
