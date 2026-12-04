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
});
