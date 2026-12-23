export async function spread(page) {
  await visit.apply(null, arguments);
}

async function visit(page) {
  await page.goto('/room?x=1');
}

export async function thrown(page) {
  if (!page) throw new Error('missing ' + (await visit(page)));
}

export async function loopDefault(page) {
  for (const { value = await visit(page) } of [1]) console.log(value);
}

export async function plainThrow(page) {
  if (!page) throw new Error('missing page');
}

export async function viaOpener(page) {
  const opener = await page.opener();
  await opener.goto('/room?x=1');
}

export async function viaContextPages(page) {
  await page.context().pages();
}

export async function viaPageEvent(page) {
  const other = await page.context().waitForEvent('page');
  await other.goto('/room?x=1');
}

export async function eventByName(page, name, first) {
  if (first) {
    return page.waitForEvent(name);
  }
  return page.waitForEvent(name);
}
