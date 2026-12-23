export async function openOneOf(page, short) {
  if (short) {
    await page.goto('/short?ref=a');
  } else {
    await page.goto('/long');
  }
}

export async function openEach(page, urls) {
  for (const url of urls) {
    await page.goto(url);
  }
}

export async function openInTry(page) {
  try {
    await page.goto('/try?x=1');
  } finally {
    await page.waitForLoadState();
  }
}

export async function openBySwitch(page, kind) {
  switch (kind) {
    case 'a':
      await page.goto('/switch-a');
      break;
    default:
      await page.goto('/switch-b');
  }
}

export async function openInNewPage(context, url) {
  const tab = await context.newPage();
  await tab.goto(url);
}

export async function openMaybe(page, url) {
  if (!url) return;
  await page.goto(url);
}
