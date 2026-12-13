test("returns", async ({ page }) => {
  await page.goto("/returns");
  await page.getByTestId("returns").click();
});
