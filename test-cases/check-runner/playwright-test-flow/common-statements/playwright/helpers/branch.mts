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

declare function unknownCheck(page: unknown): Promise<void>;
