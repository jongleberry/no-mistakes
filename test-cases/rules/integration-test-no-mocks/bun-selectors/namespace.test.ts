import * as suite from "bun:test";
import nock from "nock";
suite.test("loads", () => import("remote"));
