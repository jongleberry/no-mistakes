export async function guardIfOpts(page: any, opts?: { label?: string }) {
  if (opts) {
    await page.getByText(opts.label).click();
  }
}

export async function guardIfNestedRecord(
  page: any,
  prefs: { nested?: { url?: string } },
) {
  if (prefs.nested) {
    await page.getByText(prefs.nested.url).click();
  }
}

export async function guardIfChainMember(page: any, a?: { b?: { url?: string } }) {
  if (a) {
    const url = a?.b.url;
    await page.getByText(url).click();
  }
}

export async function guardIfChainComputed(
  page: any,
  a?: { b?: Record<string, string> },
  key = 'url',
) {
  if (a && a.b) {
    const url = a?.b[key];
    await page.getByText(url).click();
  }
}

export async function guardSwitchOpts(page: any, mode: string, opts?: { label?: string }) {
  switch (mode) {
    case 'a':
      return opts.label;
    default:
      return 'x';
  }
}

export async function guardTernaryConsequent(page: any, opts?: { label?: string }) {
  const label = opts ? opts.label : 'Submit';
  await page.getByText(label).click();
}

export async function guardTernaryAlternate(page: any, opts?: { label?: string }) {
  const label = !opts ? 'Submit' : opts.label;
  await page.getByText(label).click();
}

export async function guardLogicalAnd(page: any, opts?: { label?: string }) {
  const label = opts && opts.label;
  await page.getByText(label).click();
}

export async function guardLogicalOr(page: any, fallback: string, opts?: { label?: string }) {
  const label = fallback || opts.label;
  await page.getByText(label).click();
}

export async function guardLogicalCoalesce(
  page: any,
  fallback: string,
  opts?: { label?: string },
) {
  const label = fallback ?? opts.label;
  await page.getByText(label).click();
}

export async function guardLoopBody(page: any, opts?: { label?: string }) {
  const items = ['a', 'b'];
  for (const item of items) {
    console.log(item, opts.label);
  }
}

export async function guardTryCatch(page: any, opts?: { label?: string }) {
  try {
    console.log(opts.label);
  } catch {
    console.log('caught');
  }
}

export async function guardEarlyReturn(page: any, opts?: { label?: string }) {
  if (!opts) return;
  await page.getByText(opts.label).click();
}

export async function guardEarlyThrow(page: any, opts?: { label?: string }) {
  if (!opts) throw new Error('missing');
  await page.getByText(opts.label).click();
}

export async function plainUnguardedMember(page: any, opts?: { label?: string }) {
  await page.getByText(opts.label).click();
}

export async function guardHelperCall(page: any, opts?: { label?: string }) {
  if (opts) {
    await plainUnguardedMember(page, opts);
  }
}

export async function uncalledCallback(page: any, opts?: { label?: string }) {
  const read = () => opts.label;
  console.log(read);
}

export async function crashTryFinally(page: any, opts?: { label?: string }) {
  try {
    console.log(opts.label);
  } finally {
    console.log('done');
  }
}

export async function crashAfterNonExitingIf(page: any, flag: boolean, opts?: { label?: string }) {
  if (flag) {
    console.log('ok');
  }
  console.log(opts.label);
}

export async function missingFieldFallbackDisallowed(page: any, prefs: { url?: string }) {
  const url = prefs.url ?? '/private/admin';
  await page.goto(url);
}

export async function optionalComputedDisallowed(page: any, a?: Record<string, string>) {
  const url = a?.['b'];
  await page.goto(url);
}
