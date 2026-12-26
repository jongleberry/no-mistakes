import { expect } from '../fixtures.mts';

const ITEMS = ['a', 'b'];

export async function actIf(page: any, flag: boolean) {
  if (flag) await page.getByRole('button').click();
}

export async function actSwitch(page: any, kind: string) {
  switch (kind) {
    case 'a':
      await page.getByRole('button').click();
      break;
  }
}

export async function actLoop(page: any) {
  for (const item of ITEMS) {
    await page.getByRole('button', { name: item }).click();
  }
}

export async function actTry(page: any) {
  try {
    await page.getByRole('button').click();
  } catch {
    void 0;
  }
}

export async function actHelper(page: any, flag: boolean) {
  await actIf(page, flag);
}

export async function actStep(page: any, testObj: any) {
  await testObj.step('act', async () => {
    await page.getByRole('button').click();
  });
}

export async function assertIf(page: any, flag: boolean) {
  if (flag) await expect(page.getByRole('heading')).toBeVisible();
}

export async function assertSwitch(page: any, kind: string) {
  switch (kind) {
    case 'a':
      await expect(page.getByRole('heading')).toBeVisible();
      break;
  }
}

export async function assertLoop(page: any) {
  for (const item of ITEMS) {
    await expect(page.getByRole('button', { name: item })).toBeVisible();
  }
}

export async function assertTry(page: any) {
  try {
    await expect(page.getByRole('heading')).toBeVisible();
  } catch {
    void 0;
  }
}

export async function assertHelper(page: any, flag: boolean) {
  await assertIf(page, flag);
}

export async function assertStep(page: any, testObj: any) {
  await testObj.step('assert', async () => {
    await expect(page.getByRole('heading')).toBeVisible();
  });
}
