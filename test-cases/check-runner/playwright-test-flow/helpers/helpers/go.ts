export async function go(page, { url = '/a?x=1' }) {
  await page.goto(url);
}
