import { job } from "./job";
import { test } from "vitest";
import { register } from "worker";
register(job);
test("worker", () => job("fixtures"));
