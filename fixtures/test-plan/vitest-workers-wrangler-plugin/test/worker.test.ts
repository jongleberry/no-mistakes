import { SELF } from "cloudflare:test";
import { expect, it } from "vitest";

it("responds from staging", async () => {
  const res = await SELF.fetch("https://example.com/");
  expect(await res.text()).toBe("staging");
});
