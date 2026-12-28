import { describe, expect, test } from "bun:test";
import { load } from "./collection-control-lazy";
describe("group", () => {
  test("load", async () => expect((await load()).a).toBe(1));
});
