import { forGroup, sharedPage, step, title } from "@company/groups";
import { customTest as verified } from "./fixture";
import { forGroup as helper } from "./roles";
import { customTest, test, test as renamed } from "@company/fixtures";

test.beforeEach(async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

test("publish from package", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

renamed("publish with alias", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

customTest.beforeEach(async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

customTest("publish with custom fixture", async ({ page }) => {
  await page.goto("/");
  await page.getByText("Publish entry").click();
});

forGroup("editor", () => {
  customTest.beforeEach(async ({ page }) => {
    await step("prepare", async () => {
      await page.goto("/");
      await page.getByText("Publish entry").click();
    });
  });
  customTest("nested publish", async ({ page }) => {
    await step("open", async () => {
      await page.goto("/");
      await page.getByText("Publish entry").click();
    });
  });
  customTest("nested review", async ({ page: tab }) => {
    await tab.goto("/");
    await tab.getByText("Publish entry").click();
  });
  customTest("nested fixtures", async (fixtures) => {
    await fixtures.page.goto("/");
    await fixtures.page.getByText("Publish entry").click();
  });
  customTest.afterEach(async ({ page }) => {
    await page.goto("/");
  });
});

forGroup("author", () => {
  customTest.beforeAll("setup", async ({ page }) => {
    await page.goto("/");
  });
  customTest("dialog publish", async ({ dialog }) => {
    await dialog.getByText("Publish entry").click();
  });
  verified("verified publish", async ({ page }) => {
    await helper("step", async (role) => {
      await page.goto("/");
    });
  });
  customTest.afterAll("cleanup", async ({ page }) => {
    await page.goto("/");
  });
});

forGroup("reviewers", () => {
  verified("verified without fixtures", async () => {
    await sharedPage.goto("/");
  });
  customTest(title, async ({ page }) => {
    await page.goto("/");
  });
});

verified("captured page", async ({ page }) => {
  await helper("role details", async ({ length }) => {
    await page.goto("/");
  });
  await step("plain step", async (role) => {
    await page.goto("/");
  });
  await step(async () => {
    await page.goto("/");
  });
});
