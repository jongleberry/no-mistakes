import { mock, test } from "bun:test";
import { run } from "./before-helper";
run();
mock.module("./before", () => ({ scan: () => [] }));
test("same helper after registration", () => run());
