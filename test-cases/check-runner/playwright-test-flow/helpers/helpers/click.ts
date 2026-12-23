export async function clickWith(page, options) {
  await page.getByRole('button').click(options);
}
