import { test } from "@playwright/test";

test("clicks", async ({ page }) => {
  await page.goto("/items");
  await page.getByRole("button", { name: "Save" }).click();
});

test("clicks when trial is false", async ({ page }) => {
  await page.goto("/items");
  await page.getByRole("button", { name: "Save" }).click({ trial: false });
});

test("clicks when a later property clears trial", async ({ page }) => {
  await page.goto("/items");
  await page.getByRole("button", { name: "Save" }).click({ ...{ trial: true }, trial: false });
});

test("clicks when a later computed key hides trial", async ({ page }) => {
  let name = "delay";
  await page.goto("/items");
  await page.getByRole("button", { name: "Save" }).click({ trial: true, [name]: 1 });
});

test("clicks when trial is not a static boolean", async ({ page }) => {
  let extra = { delay: 1 };
  await page.goto("/items");
  await page.getByRole("button", { name: "Save" }).click({ trial: 1, ...extra });
});

test("clicks inside an invoked function", async ({ page }) => {
  await page.goto("/items");
  await (async () => {
    await page.getByRole("button", { name: "Save" }).click();
  })();
});

test("clicks the page", async ({ page }) => {
  const screen = page;
  await screen.goto("/alias");
  await screen.click("button");
});

test("double clicks", async ({ page }) => {
  await page.goto("/items");
  await page.getByRole("row").dblclick();
});

test("fills", async ({ page }) => {
  await page.goto("/items");
  await page.getByLabel("Name").fill("Ada");
});

test("presses", async ({ page }) => {
  await page.goto("/items");
  await page.getByLabel("Name").press("Enter");
});

test("types", async ({ page }) => {
  await page.goto("/items");
  await page.getByLabel("Name").type("Ada");
});

test("presses sequentially", async ({ page }) => {
  await page.goto("/items");
  await page.getByLabel("Name").pressSequentially("Ada");
});

test("selects", async ({ page }) => {
  await page.goto("/items");
  await page.getByLabel("Size").selectOption("m");
});

test("checks", async ({ page }) => {
  await page.goto("/items");
  await page.getByLabel("Agree").check();
});

test("unchecks", async ({ page }) => {
  await page.goto("/items");
  await page.getByLabel("Agree").uncheck();
});

test("sets files", async ({ page }) => {
  await page.goto("/items");
  await page.getByLabel("Upload").setInputFiles("a.txt");
});

test("drags", async ({ page }) => {
  await page.goto("/items");
  await page.getByRole("button", { name: "From" }).dragTo(page.getByRole("button", { name: "To" }));
});

test("taps", async ({ page }) => {
  await page.goto("/items");
  await page.getByRole("button").tap();
});

test("clicks inside a step", async ({ page }) => {
  await page.goto("/step");
  await test.step("save", async () => {
    await page.getByRole("button", { name: "Save" }).click();
  });
});
