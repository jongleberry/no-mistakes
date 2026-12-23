export async function visit(page, { url = '/' }) {
  await page.goto(url);
}

export async function logThenVisit(page, options) {
  console.log(options);
  await visit(page, options);
}

export async function forward(page, options) {
  await visit(page, options);
}

export async function visitAfterMethod(options) {
  options.log();
  await options.page.goto('/room?x=1');
}

export async function visitFixtureAfterLog(options) {
  console.log(options);
  await options.page.goto('/room?x=1');
}

export async function destructureAfterMethod(options) {
  options.log();
  await visit(options.page, options);
}
