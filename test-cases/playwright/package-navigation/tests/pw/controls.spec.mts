import { test } from "@playwright/test";
import { navigateTo } from "../nav.mts";

class Profile {
  constructor(private readonly page) {}

  async open() {
    await navigateTo(this.page, "/profile");
  }
}

test("page and options are not destinations", async (fixtures) => {
  const { page: tab } = fixtures;
  await navigateTo(fixtures.page, "/profile");
  await navigateTo(tab, "/profile");
  await navigateTo(tab, { timeout: 500 }, "/profile");
  await new Profile(tab).open();
});

test("renamed page", async ({ page: browserTab }) => {
  await navigateTo(browserTab, "/profile");
});
