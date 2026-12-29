import { test as run } from "bun:test";
import nock from "nock";
run("loads", () => import("remote"));
