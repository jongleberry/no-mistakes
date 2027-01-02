export async function helperOpaqueProp(
  page: any,
  { label = chooseLabel() }: { label?: string; other?: string } = {},
) {
  await page.goto('/home');
  await page.getByText(label).click();
}

function chooseLabel() {
  return 'Go';
}
