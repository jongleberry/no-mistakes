import type { Page } from '@playwright/test';
import { expect, test } from '../fixtures.mts';
import { CatalogPage } from '../support/catalog-page.mts';

declare const labels: string[];
declare const items: Page[];
declare const sessionPage: Page;
declare const api: { send(payload: unknown): Promise<void> };
declare function seed(data: unknown): Promise<void>;
declare function visitRestricted(p: Page): Promise<void>;

class DataBag {
  constructor(readonly data: unknown) {}
}

async function getFormattedLabels(page: Page) {
  await page.goto('/catalog');
  const formatted = labels.map((l) => l.trim());
  return formatted;
}

test('awaited call receiving inline mapped value stays clean', async ({ page }) => {
  await seed(labels.map((l) => l.trim()));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited calls receiving stored formatted value, container, new, and member call stay clean', async ({ page }) => {
  const ids = labels.map((l) => l.trim());
  await seed(ids);
  const payload = { data: ids };
  await seed(payload);
  const bag = new DataBag(ids);
  await api.send(bag);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Promise.resolve, Promise.all, and await on synchronous formatted values stay clean', async ({ page }) => {
  const normalize = (l: string) => l.trim();
  await Promise.resolve(normalize(' x '));
  await Promise.all(labels.map((l) => l.trim()));
  const formatted = normalize(' x ');
  await Promise.all([formatted]);
  await formatted;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited helper and page-object method returning formatted values stay clean', async ({ page }) => {
  await getFormattedLabels(page);
  const screen = new CatalogPage(page);
  await screen.getFormattedLabels();
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('awaited Promise.all mapping a click callback stays incomplete', async ({ page }) => {
  const clickAction = (p: Page) => p.getByRole('button').click();
  await Promise.all(items.map(clickAction));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred helper-calling callback awaited later stays incomplete', async ({ page }) => {
  const open = (p: Page) => visitRestricted(p);
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

declare const counts: number[];

async function getSerializedLabels(page: Page) {
  await page.goto('/catalog');
  return labels.map((l) => JSON.stringify(l));
}

test('awaited plain and member calls receiving built-in mapped values stay clean', async ({ page }) => {
  await seed(labels.map((l) => String(l)));
  await seed(labels.map((l) => Number(l)));
  await seed(labels.map((l) => Boolean(l)));
  await seed(labels.map((l) => encodeURIComponent(l)));
  await seed(counts.map((n) => Math.round(n)));
  await seed(counts.map((n) => Number.isFinite(n)));
  await api.send(labels.map((l) => JSON.stringify(l)));
  await api.send(labels.map((l) => Array.isArray(l)));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('containers, new, Promise.all, Promise.resolve, and await on built-in mapped values stay clean', async ({ page }) => {
  const toJson = (l: string) => JSON.stringify(l);
  const encoded = labels.map((l) => encodeURIComponent(l));
  const payload = { data: encoded, serialized: labels.map(toJson) };
  await seed(payload);
  await api.send([encoded]);
  const bag = new DataBag(encoded);
  await api.send(bag);
  await Promise.resolve(toJson('x'));
  await Promise.all(labels.map((l) => String(l)));
  const serialized = toJson('x');
  await Promise.all([serialized]);
  await serialized;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('helper, page-object, and test returns with built-in mapped values stay clean', async ({ page }) => {
  await getSerializedLabels(page);
  const screen = new CatalogPage(page);
  await screen.getSerializedLabels();
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
  return labels.map((l) => String(l));
});

test('shadowed String built-in awaited later stays incomplete', async ({ page }) => {
  const String = visitRestricted;
  const open = (p: Page) => String(p);
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('shadowed JSON.stringify built-in awaited later stays incomplete', async ({ page }) => {
  const JSON = { stringify: visitRestricted };
  const open = (p: Page) => JSON.stringify(p);
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('non-builtin unshadowed Promise.resolve wrapping tracked param stays incomplete', async ({ page }) => {
  const wrap = (p: Page) => Promise.resolve(p);
  const pending = wrap(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('JSON.stringify with null replacer and JSON.parse stay clean', async ({ page }) => {
  await seed(labels.map((l) => JSON.stringify(l, null, 2)));
  await seed(labels.map((l) => JSON.parse(l)));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('shadowed console.log awaited later stays incomplete', async ({ page }) => {
  const console = { log: visitRestricted };
  const open = (p: Page) => console.log(p);
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred page popup listener registration awaited later stays incomplete', async ({ page }) => {
  const listen = (p: Page) => p.on('popup', (popup) => popup.goto('/restricted'));
  const registered = listen(sessionPage);
  await registered;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('JSON.stringify with replacer callback awaited later stays incomplete', async ({ page }) => {
  const serialize = (p: Page) =>
    JSON.stringify([p], (_key, value) => {
      if (value === p) {
        value.getByRole('button').click();
        return null;
      }
      return value;
    });
  const pending = serialize(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred page-object call from inline new awaited later stays incomplete', async ({ page }) => {
  const open = (p: Page) => new CatalogPage(p).open();
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred page-object call from stored and assigned new awaited later stays incomplete', async ({ page }) => {
  const open = (p: Page) => {
    const first = new CatalogPage(p);
    let second: CatalogPage;
    second = first;
    return second.open();
  };
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('deferred waitForEvent promise chain awaited later stays incomplete', async ({ page }) => {
  const open = (p: Page) => p.waitForEvent('popup').then((popup) => popup.goto('/restricted'));
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

class CookieBanner {
  constructor(readonly page: Page) {}

  async accept() {
    await this.page.getByRole('button', { name: 'Accept' }).click();
  }

  async dismiss() {
    await this.page.getByRole('button', { name: 'Dismiss' }).click();
  }

  async status() {
    await this.page.goto('/consent');
    return 'closed';
  }
}

declare function runWithPage(fn: (p: Page) => unknown): Promise<void>;
declare const rows: Array<{ id: string; at: string; tags: Set<string> }>;
declare const rawJson: string[];

test('inline new CookieBanner accept passed to awaited helper stays incomplete', async ({ page }) => {
  await runWithPage((p) => new CookieBanner(p).accept());
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored CookieBanner binding calling dismiss passed to awaited helper stays incomplete', async ({ page }) => {
  const dismiss = (p: Page) => {
    const banner = new CookieBanner(p);
    return banner.dismiss();
  };
  await runWithPage(dismiss);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('assigned CookieBanner binding calling status deferred and awaited later stays incomplete', async ({ page }) => {
  const checkStatus = (p: Page) => {
    let banner: CookieBanner;
    banner = new CookieBanner(p);
    return banner.status();
  };
  const pending = checkStatus(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('async listener awaiting new CookieBanner accept stays incomplete', async ({ page }) => {
  page.on('dialog', async (p) => {
    await new CookieBanner(p as unknown as Page).accept();
  });
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Object inspection and cloning built-ins mapped before awaited calls stay clean', async ({ page }) => {
  await seed(rows.map((r) => Object.keys(r)));
  await seed(rows.map((r) => Object.values(r)));
  await seed(rows.map((r) => Object.entries(r)));
  await api.send(rows.map((r) => Object.fromEntries(Object.entries(r))));
  await api.send(rows.map((r) => Object.assign({}, r)));
  await api.send(rows.map((r) => Object.hasOwn(r, 'id')));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Array.from, Array.of, Date.parse, Date.UTC, structuredClone, String.fromCharCode, URL.canParse, and btoa stay clean', async ({ page }) => {
  await seed(rows.map((r) => Array.from(r.tags)));
  await seed(rows.map((r) => Array.of(r.id)));
  await seed(rows.map((r) => Date.parse(r.at)));
  await seed(counts.map((n) => Date.UTC(2026, 0, n)));
  await seed(rows.map((r) => structuredClone(r)));
  await api.send(counts.map((n) => String.fromCharCode(n)));
  await api.send(labels.map((l) => URL.canParse(l)));
  await api.send(labels.map((l) => btoa(l)));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('two-argument Array.from with callback awaited later stays incomplete', async ({ page }) => {
  const runFrom = (p: Page) => Array.from([p], visitRestricted);
  const pending = runFrom(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread-argument Array.from awaited later stays incomplete', async ({ page }) => {
  const runFromSpread = (p: Page) => Array.from(...([p] as unknown as [Page[]]));
  const pending = runFromSpread(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('spread-argument JSON.stringify awaited later stays incomplete', async ({ page }) => {
  const runJsonSpread = (p: Page) => JSON.stringify(...([p] as unknown as [unknown]));
  const pending = runJsonSpread(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('two-argument JSON.parse with reviver awaited later stays incomplete', async ({ page }) => {
  const parseWithReviver = (p: Page) => JSON.parse(rawJson[0], (_k, _v) => visitRestricted(p));
  const pending = parseWithReviver(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Object.groupBy with callback awaited later stays incomplete', async ({ page }) => {
  const groupPages = (p: Page) => Object.groupBy([p], visitRestricted);
  const pending = groupPages(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('shadowed Object.keys built-in awaited later stays incomplete', async ({ page }) => {
  const Object = { keys: visitRestricted };
  const open = (p: Page) => Object.keys(p);
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('shadowed structuredClone built-in awaited later stays incomplete', async ({ page }) => {
  const structuredClone = visitRestricted;
  const open = (p: Page) => structuredClone(p);
  const pending = open(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Object.assign forwarding page to goto stays incomplete', async ({ page }) => {
  const open = (p: Page) => Object.assign({}, { page: p }).page.goto('/restricted');
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('in-place Object.assign mutation forwarding page stays incomplete', async ({ page }) => {
  const open = (p: Page) => {
    const box: { page?: Page } = {};
    Object.assign(box, { page: p });
    return box.page!.goto('/restricted');
  };
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('stored Object.assign binding calling click deferred stays incomplete', async ({ page }) => {
  const click = (p: Page) => {
    const wrapped = Object.assign({}, { page: p });
    return wrapped.page.getByRole('button').click();
  };
  const pending = click(sessionPage);
  await pending;
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Object.values forwarding page to goto stays incomplete', async ({ page }) => {
  const open = (p: Page) => Object.values({ page: p })[0].goto('/restricted');
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Object.entries forwarding page to goto stays incomplete', async ({ page }) => {
  const open = (p: Page) => Object.entries({ page: p })[0][1].goto('/restricted');
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Object.fromEntries forwarding page to goto stays incomplete', async ({ page }) => {
  const open = (p: Page) => Object.fromEntries([['page', p]]).page.goto('/restricted');
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Object.freeze forwarding page to goto stays incomplete', async ({ page }) => {
  const open = (p: Page) => Object.freeze({ page: p }).page.goto('/restricted');
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Array.from forwarding page to goto stays incomplete', async ({ page }) => {
  const open = (p: Page) => Array.from([p])[0].goto('/restricted');
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('Array.of forwarding page to goto stays incomplete', async ({ page }) => {
  const open = (p: Page) => Array.of(p)[0].goto('/restricted');
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('structuredClone forwarding page to goto stays incomplete', async ({ page }) => {
  const open = (p: Page) => structuredClone({ page: p }).page.goto('/restricted');
  await open(sessionPage);
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('constructed CookieBanner forwarded through Object.freeze stays incomplete', async ({ page }) => {
  await runWithPage((p) => Object.freeze(new CookieBanner(p)).accept());
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});

test('chaining sync methods on forwarding and primitive built-ins stays clean', async ({ page }) => {
  await seed(rows.map((r) => Array.from(r.tags).join(',')));
  await seed(rows.map((r) => Object.values(r).join(',')));
  await page.waitForResponse((r) => Object.keys(r).includes('ok'));
  await page.goto('/catalog');
  await expect(page.getByRole('heading')).toBeVisible();
  await page.getByRole('button').click();
});
