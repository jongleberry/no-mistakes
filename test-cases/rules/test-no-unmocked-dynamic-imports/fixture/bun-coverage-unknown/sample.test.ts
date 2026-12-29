import { test } from "bun:test";
import * as loaders from "./shared";
test("unknown", () => loaders[process.env.NAME!]());
