import { expect, test, type Page } from "@playwright/test";
import { externalLocator, externalPage } from "./external.js";

const consume = (value: unknown) => Boolean(value);

function getByTestId(id: string) {
  return id;
}

test("actions, assertions and opaque helpers", async ({ page }) => {
  await page.getByTestId("save").click();
  await expect(page.locator(".save")).toBeVisible();
  void page.getByTestId("save").click();
  void page.title();
  consume(page.getByTestId("save"));
  void getByTestId("save");
  void externalLocator(page);
  void externalPage.getByTestId("save");
  void page.keyboard.locator(".save");
  void page.first();
  void page["notAMethod"]();

  const pageLike = { getByTestId };
  void pageLike.getByTestId("save");
  void externalLocator(page)?.first();
  void ((page) => page.getByTestId("save"))(pageLike);

  let changing = page;
  changing = externalPage;
  void changing.getByTestId("save");
});

test("unproven helper results", ({ page }) => {
  async function asyncLocator() {
    return page.getByTestId("save");
  }
  function* generatorLocator() {
    return page.getByTestId("save");
  }
  function conditionalLocator() {
    if (Math.random() > 0.5) return "not a locator";
    return page.getByTestId("save");
  }
  function empty() {}
  function recurse(): ReturnType<Page["locator"]> {
    return recurse();
  }
  const identity = (value: unknown) => value;
  const cycle = () => identity(cycle());
  void asyncLocator();
  void generatorLocator();
  void conditionalLocator();
  void empty();
  void recurse();
  void cycle();
});

test("ignores a replaced fixture page", (fixtures) => {
  fixtures.page = { getByTestId: () => 0 };
  void fixtures.page.getByTestId("save");
});

test("ignores a fixture page replaced through an alias", (fixtures) => {
  const alias = fixtures;
  alias.page = { getByTestId: () => 0 };
  void fixtures.page.getByTestId("save");
});

test("ignores a fixture page read through an alias", (fixtures) => {
  const alias = fixtures;
  const again = alias;
  fixtures.page = { getByTestId: () => 0 };
  void alias.page.getByTestId("save");
  void again.page.getByTestId("save");
});

test("does not treat null as an omitted object property", ({ page }) => {
  const save = ({ target = page }) => target.getByTestId("save");
  void save({ target: null });
});

test("does not treat null as an omitted page", ({ page }) => {
  const save = (target = page) => target.getByTestId("save");
  const forward = (target) => save(target);
  void save(null);
  void forward(null);
});

test("ignores a reassigned fixture", ({ page }) => {
  page = { getByTestId: () => 0 };
  const save = (target) => target.getByTestId("save");
  void save(page);
  void page.getByTestId("save");
});

test("ignores an object default that is not a locator", () => {
  const save = ({ target } = { target: { getByTestId } }) => target.getByTestId("save");
  void save();
});

test("keeps an explicit non-locator argument", ({ page }) => {
  const save = (target = page) => target.getByTestId("save");
  void save({ getByTestId });
  const mobile = true;
  void (mobile ? "mobile" : "desktop");
  const alias = page;
  void (mobile ? alias.url() : alias.title());
  const recursive = (target = recursive()) => target;
  void recursive();
});

function independent(page: { getByTestId(id: string): string }) {
  void page.getByTestId("save");
}
independent({ getByTestId });
