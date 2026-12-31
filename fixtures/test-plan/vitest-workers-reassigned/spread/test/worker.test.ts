import { SELF } from "cloudflare:test";
import { expect, it } from "vitest";

it("responds", async () => {
  const res = await SELF.fetch("https://example.com/");
  expect(res.ok).toBe(true);
});
