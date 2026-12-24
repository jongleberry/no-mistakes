import { expect, test } from "@playwright/test";
import { ListPage } from "./list-page.mjs";

let list;
let requests = [];
let shared;

test.beforeEach(async ({ page }) => {
  list = new ListPage(page);
  requests = [];
  page.on("request", (request) => requests.push(request.url()));
  await list.open();
});

test.beforeAll(async ({ browser }) => {
  shared = await browser.newPage();
});

test("filters rows", async () => {
  list.filter = "open"; // report
  requests = requests.filter((url) => url.includes("/rows"));
  shared.count = 1; // report
  expect(requests).toHaveLength(1);
});
