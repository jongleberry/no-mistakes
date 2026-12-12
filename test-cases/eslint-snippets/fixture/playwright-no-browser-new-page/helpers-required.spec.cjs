const { test } = require("@playwright/test");
const { open: openPage } = require("./helpers");
const helpers = require("./helpers");
const visit = require("./visit");

test("external helpers", async ({ browser }) => {
  await openPage(browser);
  await helpers.open(browser);
  await visit(browser);
});
