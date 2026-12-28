import { test } from "bun:test";
import nock from "nock";
test("request", () => nock("https://example.org"));
