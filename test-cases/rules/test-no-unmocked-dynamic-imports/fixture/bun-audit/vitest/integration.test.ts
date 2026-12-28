import { test } from "vitest";
import nock from "nock";
test("request", () => nock("https://example.org"));
