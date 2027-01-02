export async function memberBeforeOptional(page: any, prefs?: { nested?: { label?: string } }) {
  const label = prefs.nested?.label ?? 'Submit';
  await page.getByText(label).click();
}

export async function computedBeforeOptional(page: any, prefs?: { nested?: { label?: string } }) {
  const label = prefs['nested']?.label ?? 'Submit';
  await page.getByText(label).click();
}

export async function memberBeforeOptionalComputed(
  page: any,
  prefs?: { nested?: Record<string, string> },
  key = 'label',
) {
  const label = prefs.nested?.[key] ?? 'Submit';
  await page.getByText(label).click();
}

export async function parenThenMember(page: any, a?: { b?: { c?: string } }) {
  const label = (a?.b).c ?? 'Submit';
  await page.getByText(label).click();
}

export async function parenThenMemberInChain(page: any, a?: { b?: { c?: { d?: string } } }) {
  const label = (a?.b).c?.d ?? 'Submit';
  await page.getByText(label).click();
}

export async function parenThenComputed(page: any, a?: { b?: Record<string, string> }, key = 'c') {
  const label = (a?.b)[key] ?? 'Submit';
  await page.getByText(label).click();
}

export async function parenThenComputedInChain(
  page: any,
  a?: { b?: Record<string, { d?: string }> },
  key = 'c',
) {
  const label = (a?.b)[key]?.d ?? 'Submit';
  await page.getByText(label).click();
}

export async function shortCircuitMember(page: any, a?: { b?: { url?: string } }) {
  const url = a?.b.url ?? '/home';
  await page.goto(url);
}

export async function shortCircuitComputed(page: any, a?: { b?: Record<string, string> }, key = 'url') {
  const url = a?.b[key] ?? '/home';
  await page.goto(url);
}

export async function chainedOptionalComputed(
  page: any,
  a?: Record<string, Record<string, string>>,
  k1 = 'b',
  k2 = 'url',
) {
  const url = a?.[k1]?.[k2] ?? '/home';
  await page.goto(url);
}

export async function parenThenOptionalMember(page: any, a?: { b?: { url?: string } }) {
  const url = (a?.b)?.url ?? '/home';
  await page.goto(url);
}

export async function parenNonNullThenMember(page: any, a?: { b?: { c?: string } }) {
  const label = (a?.b)!.c ?? 'Submit';
  await page.getByText(label).click();
}

export async function parenNonNullThenMemberInChain(page: any, a?: { b?: { c?: { d?: string } } }) {
  const label = (a?.b)!.c?.d ?? 'Submit';
  await page.getByText(label).click();
}

export async function nonNullMemberInChain(page: any, a?: { b?: { url?: string } }) {
  const url = a?.b!.url ?? '/home';
  await page.goto(url);
}

export async function nonNullComputedInChain(
  page: any,
  a?: Record<string, { url?: string }>,
  key = 'b',
) {
  const url = a?.[key]!.url ?? '/home';
  await page.goto(url);
}

export async function nonNullBeforeOptionalMember(page: any, a?: { b?: { url?: string } }) {
  const url = a?.b!?.url ?? '/home';
  await page.goto(url);
}

export async function nonNullTrailingChain(page: any, a?: { b?: string }) {
  const url = a?.b! ?? '/home';
  await page.goto(url);
}

export async function nestedMemberBeforeOptional(
  page: any,
  prefs: { nested?: { deep?: { url?: string } } },
) {
  const url = prefs.nested.deep?.url ?? '/home';
  await page.goto(url);
}

export async function memberBeforeOptionalUrl(
  page: any,
  prefs: { nested?: { url?: string } },
) {
  const url = prefs.nested?.url ?? '/home';
  await page.goto(url);
}

export async function keyFor(page: any) {
  page.locator('main');
  return 'url';
}
