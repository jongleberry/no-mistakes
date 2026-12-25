import { go } from './go';
import { Shelf } from '../pages/shelf';

export async function forwardUrl(page, url) {
  await go(page, { url });
}

export async function forwardThroughShelf(page, url) {
  await new Shelf(page, url).open();
}

async function pick(page, { trial = true }) {
  await page.getByRole('button').click({ trial });
}

export async function forwardTrial(page, trial) {
  await pick(page, { trial });
}
