import * as nav from './nav';
import { Dialog } from '../pages/dialog';

const probe = {
  async count(page) {
    await page.goto('/probe');
  },
};

export async function viaNamespace(page) {
  if (await nav.isVisible(page)) return;
}

export async function viaNewObject(page) {
  if (await new Dialog(page).isVisible()) return;
}

export async function viaLocalObject(page) {
  if (await probe.count(page)) return;
}

export async function viaLocator(page) {
  const dialog = page.getByRole('dialog');
  if (await dialog.isVisible()) console.log(page.url());
  if (await page.locator('main').first().isHidden()) console.log('hidden');
}
