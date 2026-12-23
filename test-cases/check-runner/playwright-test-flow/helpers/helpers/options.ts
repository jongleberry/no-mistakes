export async function openDestructured(page, { url, query = '' }) {
  await page.goto(url);
}

export async function openWith(options) {
  await options.page.goto(options.url);
}

export async function openFallback(page, url = '/fallback?sort=1') {
  await page.goto(url);
}

export async function openItem(page, id) {
  await page.goto(`/items/${id}?tab=info`);
}

const ORDERS = '/orders?status=open';

export async function openOrders(page) {
  await page.goto(ORDERS);
}
