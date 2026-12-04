import { test, type Page } from "@playwright/test";

function saveButton(page: Page) {
  const save = page.getByTestId("save");
  return save;
}
const forward = (page: Page) => saveButton(page);

test("locators returned by local helpers", ({ page }) => {
  const localSave = () => page.locator(".save");
  void localSave();
  void forward(page);
  const returned = forward(page);
  void returned.first();
  saveButton(page);
  void (() => page.getByText("Save"))();

  function nested() {
    void page.getByText("Save");
  }
  nested();

  const save = (target = page) => target.getByTestId("save");
  void save();
  void save(undefined);
  void save(page);
  const mobile = true;
  void (mobile ? page.getByTestId("mobile") : page.getByTestId("desktop"));
  const alias = page;
  void (mobile ? alias.url() : alias.getByTestId("save"));
  void (mobile ? alias.getByTestId("save") : alias.url());
  const recursive = (target = recursive()) => page.getByTestId("save");
  void recursive();

  function saveObject({ page }) {
    return page.getByTestId("save");
  }
  void saveObject({ page });
  const forward = (target) => save(target);
  void forward();
  void forward(undefined);
  const boxed = { page };
  void saveObject(boxed);
  function currentPage() {
    return page;
  }
  void saveObject({ page: currentPage() });
  const id = (value) => value;
  void id(id(page.getByTestId("save")));
  const named = ({ target } = { target: page }) => target.getByTestId("save");
  void named();
  const other = { getByTestId: (_id: string) => "nope" };
  const pick = (target: { getByTestId(id: string): unknown }) => target.getByTestId("save");
  void (mobile ? pick(other) : pick(page));
});

test("destructures the fixture page", (fixtures) => {
  const { page } = fixtures;
  void page.getByTestId("save");
});

test("reports a page after a reassigned alias", (fixtures) => {
  let alias = fixtures;
  alias = { page: { getByTestId: (_id: string) => 0 } };
  alias.page = { getByTestId: (_id: string) => 0 };
  void fixtures.page.getByTestId("save");
});

test("uses an explicit undefined object property", ({ page }) => {
  const save = ({ target = page }) => target.getByTestId("save");
  void save({ target: undefined });
  void save({ target: void 0 });
});
