import { test } from "bun:test";
import { run } from "./preload-helper";
test("preloaded dependency", () => run());
