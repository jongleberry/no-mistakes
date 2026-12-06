import { expect, test } from "@playwright/test";

async function run(action) {
  await action();
}

test("clicks inside a step", async ({ page }) => {
  await page.goto("/editor");
  await test.step("save", async () => {
    await page.getByRole("button", { name: "Save" }).click();
  });
});

test("clicks through a callback helper", async ({ page }) => {
  await page.goto("/editor");
  await run(async () => {
    await page.getByRole("button", { name: "Save" }).click();
  });
});

async function runOn(action, page) {
  await action(page);
}

async function runAlias(cb) {
  const invoke = cb;
  await invoke();
}

test("clicks through an omitted callback default", async ({ page }) => {
  function act(cb = () => page.click("button")) {
    return cb();
  }
  await page.goto("/editor");
  await act();
});

test("clicks through an explicit undefined callback default", async ({ page }) => {
  function act(cb = () => page.click("button")) {
    return cb();
  }
  await page.goto("/editor");
  await act(undefined);
});

test("clicks through a forwarded undefined callback default", async ({ page }) => {
  function act(cb = () => page.click("button")) {
    return cb();
  }
  function forward(cb) {
    return act(cb);
  }
  await page.goto("/editor");
  await forward(undefined);
});

test("clicks through a forwarded callback", async ({ page }) => {
  function run(cb) {
    cb(() => page.click("button"));
  }
  await page.goto("/editor");
  await run((next) => next());
});

test("clicks through a callback alias", async ({ page }) => {
  await page.goto("/editor");
  await runAlias(async () => {
    await page.getByRole("button", { name: "Save" }).click();
  });
});

test("clicks through a callback argument", async ({ page }) => {
  await page.goto("/editor");
  await runOn(async (screen) => {
    await screen.getByRole("button", { name: "Save" }).click();
  }, page);
});

test("clicks inside a poll", async ({ page }) => {
  await page.goto("/editor");
  await expect
    .poll(async () => {
      await page.getByRole("button", { name: "Save" }).click();
      return "Saved";
    })
    .toBe("Saved");
});
