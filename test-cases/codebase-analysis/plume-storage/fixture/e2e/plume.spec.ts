import { expect, test } from "@playwright/test";
test("plume", async ({ context }, info) => {
  const values = (await context.cookies()).map((cookie) => cookie.value);
  expect(values).toEqual(info.project.name === "sunbird" ? ["amber"] : []);
});
