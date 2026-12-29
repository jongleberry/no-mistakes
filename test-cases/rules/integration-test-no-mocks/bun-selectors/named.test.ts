import { test } from "bun:test";
import nock from "nock";
test("loads", () => import("remote"));
