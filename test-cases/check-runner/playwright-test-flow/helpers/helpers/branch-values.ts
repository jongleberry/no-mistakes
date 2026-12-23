export async function dialogState(page) {
  if (await page.getByRole('dialog').isVisible()) return 'open';
  return 'closed';
}
