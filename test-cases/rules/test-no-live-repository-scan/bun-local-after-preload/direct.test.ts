import { mock, test } from "bun:test";
import { direct } from "./shelf";
mock.module("./shelf", () => ({ direct: () => [] }));
test("local replacement", () => direct());
