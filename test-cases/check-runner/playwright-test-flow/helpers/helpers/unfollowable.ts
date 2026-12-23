import { retry } from 'external-retry';

export async function reassigned(page, url) {
  url = url + '?again=1';
  await page.goto(url);
}

export function* generated(page) {
  yield page.goto('/generated');
}

export async function rest(page, ...urls) {
  await page.goto(urls[0]);
}

export async function mutable(page) {
  let url = '/mutable';
  await page.goto(url);
}

export async function hoisted(page) {
  return inner();
  function inner() {
    return page.goto('/hoisted');
  }
}

export async function recurse(page, url) {
  await page.goto(url);
  await recurse(page, url);
}

export async function escapes(page) {
  await retry(page);
}

export const wrapped = retry(async (page) => {
  await page.goto('/wrapped');
});

export const helpers = {
  async open(page) {
    await page.goto('/object');
  },
};

export async function destructures({ page }) {
  await page.goto('/destructured');
}

export async function computedDefault(page, url = String(1)) {
  await page.goto(url);
}

export async function pick(page, first) {
  if (first) {
    return page.locator('a');
  }
  return page.locator('b');
}

export async function branchOnCall(page) {
  if (await retry(page)) {
    await page.locator('a').click();
  }
}

export async function unpacks(page, options) {
  const { url } = options;
  await page.goto(url);
}

export let replaceable = async (page) => {
  await page.goto('/replaceable');
};

export async function normalizes(page, options) {
  normalize(options);
  await page.goto(options.url);
}
