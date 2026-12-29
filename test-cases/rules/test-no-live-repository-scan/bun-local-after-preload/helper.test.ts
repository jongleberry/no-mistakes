import { mock, test } from "bun:test";
import { read } from "./reader";
mock.module("./shelf", () => ({ indirect: () => [] }));
test("local replacement through helper", () => read());
