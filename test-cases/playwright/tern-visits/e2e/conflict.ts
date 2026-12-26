export async function direct(page: import("@playwright/test").Page) {
  await page.goto("/uncertain");
}
