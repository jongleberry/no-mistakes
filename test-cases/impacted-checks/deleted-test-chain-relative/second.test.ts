import "./cycle.test";
import "./first.test";
import { test } from "vitest";

test("second imports the first test", () => {});
