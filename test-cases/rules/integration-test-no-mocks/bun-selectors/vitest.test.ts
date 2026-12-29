import { test } from "vitest";
import nock from "nock";
test("loads", () => import("remote"));
