const SIZES: Record<string, { width: number; height: number }> = {
  sm: { width: 320, height: 480 },
};

export async function helperBinary(page: any, mode: string) {
  const ready = mode === 'full';
  console.log(ready);
  await page.goto('/home');
}

export async function helperComputed(page: any, key: string) {
  await page.setViewportSize(SIZES[key]);
}

export async function helperTernary(page: any, ok: boolean) {
  const label = ok ? 'Go' : 'Back';
  await page.getByText(label).click();
}

export async function helperOptional(page: any, prefs?: { label?: string }) {
  const label = prefs?.label ?? 'Submit';
  await page.getByText(label).click();
}

export async function helperDefaultObj(page: any, { label = 'Go' } = {}) {
  await page.getByText(label).click();
}

export async function helperDefaultCall(page: any, url = chooseUrl()) {
  await page.goto(url);
}

function chooseUrl() {
  return '/a';
}
