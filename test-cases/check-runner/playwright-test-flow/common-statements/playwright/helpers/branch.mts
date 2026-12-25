export async function checkInBranch(page: unknown, flag: boolean) {
  if (flag) {
    await unknownCheck(page);
  }
}

export async function openMenu(page: any) {
  if (await page.getByRole('button', { name: 'Menu' }).isVisible()) {
    await page.getByRole('button', { name: 'Menu' }).click();
  }
}

export async function clickAll(page: any, ...labels: string[]) {
  for (const label of labels) {
    await page.getByRole('button', { name: label }).click();
  }
}

export async function openFirst(page: unknown, { rows }: any) {
  await rows.click();
}

export async function clickRows(page: any, rows: any[]) {
  for (const row of rows) {
    await row.click();
  }
}

declare function unknownCheck(page: unknown): Promise<void>;
