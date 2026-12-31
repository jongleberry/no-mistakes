import * as pw from "@playwright/test";

pw.test("context options", async ({ page, baseURL }) => {
  const inherited = await pw.request.newContext({ timeout: 10 });
  await inherited.get("items");
  const local = await pw.request.newContext({ ...defaults, baseURL: `https://app.example/v2/` });
  await local.get("items");
  await local.get("//app.example/items");
  await local.get("https://other.example/items");
  await local.get(`${baseURL}/items`);
  const unknown = await pw.request.newContext({ baseURL: "https://app.example/", ...defaults });
  await unknown.get("/items");
  await (await pw.request.newContext(options)).get("/items");
  await (await pw.request.newContext({ [key]: url })).get("items");
  await (await pw.request.newContext({ baseURL: "invalid" })).get("items");
  const pageClient = page.request;
  await pageClient.get("items");
});
