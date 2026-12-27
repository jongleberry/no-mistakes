import * as tasks from "./job";
import { test } from "vitest";
test("namespace", () => tasks.job("fixtures"));
