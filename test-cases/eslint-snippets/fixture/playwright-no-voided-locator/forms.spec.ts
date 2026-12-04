import { test as browserTest } from "@playwright/test";

browserTest("discarded locators", ({ page: fixturePage }) => {
  const page = fixturePage;
  const save = page.getByRole("button", { name: "Save" });
  void save;
  void page.locator(".save");
  void page.frameLocator("iframe").getByLabel("Save").filter({ visible: true }).first();
  void page.getByAltText("Save").last();
  void page.getByPlaceholder("Save").nth(0);
  void page.getByTitle("Save").and(save);
  void page.getByText("Save").or(save).describe("Save button");
  void page.locator("iframe").contentFrame().owner();
  page.getByTestId("bare");
  const method = "getByTestId";
  void page[method]("computed");
});

browserTest("short-circuit disposal", (fixtures) => {
  const condition = Math.random() > 0.5;
  condition && void fixtures.page.getByTestId("save");
  return void fixtures.page.locator(".save");
});

browserTest.beforeEach(async ({ browser, context }) => {
  const browserPage = await browser.newPage();
  const contextPage = await context.newPage();
  void browserPage.getByText("Save");
  void contextPage.getByText("Save");
});
