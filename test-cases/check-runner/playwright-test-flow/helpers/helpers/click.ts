export async function clickWith(page, options) {
  await page.getByRole('button').click(options);
}

export async function submit(page, options) {
  await page.getByRole('button').click(options);
}

export async function submitThrough(page, options) {
  await submit(page, options);
}

export async function submitTrial(page, { trial }) {
  await page.getByRole('button').click({ trial });
}
