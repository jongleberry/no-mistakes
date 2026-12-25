async function visit(target) {
  await target.goto('/x?x=1');
}

export async function page_locator(page) {
  const found = page.locator('a');
  await found.page().goto('/x?x=1');
}

export async function locator_locator(page) {
  const found = page.locator('b').locator('a');
  await found.page().goto('/x?x=1');
}

export async function frame_locator(page) {
  const found = page.frameLocator('iframe').locator('a');
  await found.page().goto('/x?x=1');
}

export async function page_getByAltText(page) {
  const found = page.getByAltText('a');
  await found.page().goto('/x?x=1');
}

export async function locator_getByAltText(page) {
  const found = page.locator('b').getByAltText('a');
  await found.page().goto('/x?x=1');
}

export async function frame_getByAltText(page) {
  const found = page.frameLocator('iframe').getByAltText('a');
  await found.page().goto('/x?x=1');
}

export async function page_getByLabel(page) {
  const found = page.getByLabel('a');
  await found.page().goto('/x?x=1');
}

export async function locator_getByLabel(page) {
  const found = page.locator('b').getByLabel('a');
  await found.page().goto('/x?x=1');
}

export async function frame_getByLabel(page) {
  const found = page.frameLocator('iframe').getByLabel('a');
  await found.page().goto('/x?x=1');
}

export async function page_getByPlaceholder(page) {
  const found = page.getByPlaceholder('a');
  await found.page().goto('/x?x=1');
}

export async function locator_getByPlaceholder(page) {
  const found = page.locator('b').getByPlaceholder('a');
  await found.page().goto('/x?x=1');
}

export async function frame_getByPlaceholder(page) {
  const found = page.frameLocator('iframe').getByPlaceholder('a');
  await found.page().goto('/x?x=1');
}

export async function page_getByRole(page) {
  const found = page.getByRole('a');
  await found.page().goto('/x?x=1');
}

export async function locator_getByRole(page) {
  const found = page.locator('b').getByRole('a');
  await found.page().goto('/x?x=1');
}

export async function frame_getByRole(page) {
  const found = page.frameLocator('iframe').getByRole('a');
  await found.page().goto('/x?x=1');
}

export async function page_getByTestId(page) {
  const found = page.getByTestId('a');
  await found.page().goto('/x?x=1');
}

export async function locator_getByTestId(page) {
  const found = page.locator('b').getByTestId('a');
  await found.page().goto('/x?x=1');
}

export async function frame_getByTestId(page) {
  const found = page.frameLocator('iframe').getByTestId('a');
  await found.page().goto('/x?x=1');
}

export async function page_getByText(page) {
  const found = page.getByText('a');
  await found.page().goto('/x?x=1');
}

export async function locator_getByText(page) {
  const found = page.locator('b').getByText('a');
  await found.page().goto('/x?x=1');
}

export async function frame_getByText(page) {
  const found = page.frameLocator('iframe').getByText('a');
  await found.page().goto('/x?x=1');
}

export async function page_getByTitle(page) {
  const found = page.getByTitle('a');
  await found.page().goto('/x?x=1');
}

export async function locator_getByTitle(page) {
  const found = page.locator('b').getByTitle('a');
  await found.page().goto('/x?x=1');
}

export async function frame_getByTitle(page) {
  const found = page.frameLocator('iframe').getByTitle('a');
  await found.page().goto('/x?x=1');
}

export async function page_frameLocator(page) {
  const found = page.frameLocator('iframe').locator('a');
  await found.page().goto('/x?x=1');
}

export async function locator_frameLocator(page) {
  const found = page.locator('b').frameLocator('iframe').locator('a');
  await found.page().goto('/x?x=1');
}

export async function frame_frameLocator(page) {
  const found = page.frameLocator('iframe').frameLocator('iframe').locator('a');
  await found.page().goto('/x?x=1');
}

export async function locator_first(page) {
  const found = page.locator('a').first();
  await found.page().goto('/x?x=1');
}

export async function frame_first(page) {
  const found = page.frameLocator('iframe').first().locator('a');
  await found.page().goto('/x?x=1');
}

export async function locator_last(page) {
  const found = page.locator('a').last();
  await found.page().goto('/x?x=1');
}

export async function frame_last(page) {
  const found = page.frameLocator('iframe').last().locator('a');
  await found.page().goto('/x?x=1');
}

export async function locator_nth(page) {
  const found = page.locator('a').nth(1);
  await found.page().goto('/x?x=1');
}

export async function frame_nth(page) {
  const found = page.frameLocator('iframe').nth(1).locator('a');
  await found.page().goto('/x?x=1');
}

export async function frame_owner(page) {
  const found = page.frameLocator('iframe').owner();
  await found.page().goto('/x?x=1');
}

export async function locator_filter(page) {
  const found = page.locator('a').filter({ hasText: 'x' });
  await found.page().goto('/x?x=1');
}

export async function locator_describe(page) {
  const found = page.locator('a').describe('x');
  await found.page().goto('/x?x=1');
}

export async function locator_and(page) {
  const found = page.locator('a').and(page.locator('b'));
  await found.page().goto('/x?x=1');
}

export async function locator_or(page) {
  const found = page.locator('a').or(page.locator('b'));
  await found.page().goto('/x?x=1');
}

export async function locator_contentFrame(page) {
  const found = page.locator('iframe').contentFrame().locator('a');
  await found.page().goto('/x?x=1');
}

export async function locator_page(page) {
  await page.locator('a').page().goto('/x?x=1');
}

export async function page_context(page) {
  const fresh = await page.context().newPage();
  await fresh.goto('/x?x=1');
}

export async function page_popup(page) {
  const reached = await page.waitForEvent('popup');
  await reached.goto('/x?x=1');
}

export async function page_event_close(page) {
  const reached = await page.waitForEvent('close');
  await reached.goto('/x?x=1');
}

export async function page_event_crash(page) {
  const reached = await page.waitForEvent('crash');
  await reached.goto('/x?x=1');
}

export async function page_event_domcontentloaded(page) {
  const reached = await page.waitForEvent('domcontentloaded');
  await reached.goto('/x?x=1');
}

export async function page_event_load(page) {
  const reached = await page.waitForEvent('load');
  await reached.goto('/x?x=1');
}

export async function page_event_frameattached(page) {
  const reached = await page.waitForEvent('frameattached');
  await reached.goto('/x?x=1');
}

export async function page_event_framedetached(page) {
  const reached = await page.waitForEvent('framedetached');
  await reached.goto('/x?x=1');
}

export async function page_event_framenavigated(page) {
  const reached = await page.waitForEvent('framenavigated');
  await reached.goto('/x?x=1');
}

export async function page_one_match(page) {
  const reached = await page.$('a');
  await reached.goto('/x?x=1');
}

export async function page_all_matches(page) {
  const reached = await page.$$('a');
  await reached.goto('/x?x=1');
}

export async function page_addScriptTag(page) {
  const reached = await page.addScriptTag({ path: 'a.js' });
  await reached.goto('/x?x=1');
}

export async function page_addStyleTag(page) {
  const reached = await page.addStyleTag({ path: 'a.css' });
  await reached.goto('/x?x=1');
}

export async function page_frame(page) {
  const reached = await page.frame('a');
  await reached.goto('/x?x=1');
}

export async function page_frames(page) {
  const reached = await page.frames();
  await reached.goto('/x?x=1');
}

export async function page_getByRef(page) {
  const reached = await page.getByRef('a');
  await reached.goto('/x?x=1');
}

export async function page_mainFrame(page) {
  const reached = await page.mainFrame();
  await reached.goto('/x?x=1');
}

export async function page_opener(page) {
  const reached = await page.opener();
  await reached.goto('/x?x=1');
}

export async function page_pickLocator(page) {
  const reached = await page.pickLocator();
  await reached.goto('/x?x=1');
}

export async function page_waitForSelector(page) {
  const reached = await page.waitForSelector('a');
  await reached.goto('/x?x=1');
}

export async function page_addLocatorHandler(page) {
  await page.addLocatorHandler(page.locator('a'), visit);
}

export async function page_on(page) {
  page.on('popup', visit);
}

export async function context_on(page) {
  page.context().on('page', visit);
}

export async function page_once(page) {
  page.once('popup', visit);
}

export async function context_once(page) {
  page.context().once('page', visit);
}

export async function page_addListener(page) {
  page.addListener('popup', visit);
}

export async function context_addListener(page) {
  page.context().addListener('page', visit);
}

export async function page_prependListener(page) {
  page.prependListener('popup', visit);
}

export async function context_prependListener(page) {
  page.context().prependListener('page', visit);
}

export async function page_listener_arrow(page) {
  page.on('popup', (popup) => popup.goto('/x?x=1'));
}

export async function context_listener_arrow(page) {
  page.context().on('page', (other) => other.goto('/x?x=1'));
}

export async function context_newPage(page) {
  const fresh = await page.context().newPage();
  await fresh.goto('/x?x=1');
}

export async function context_pages(page) {
  const reached = await page.context().pages();
  await reached.goto('/x?x=1');
}

export async function context_backgroundPages(page) {
  const reached = await page.context().backgroundPages();
  await reached.goto('/x?x=1');
}

export async function context_browser(page) {
  const reached = await page.context().browser();
  await reached.goto('/x?x=1');
}

export async function context_waitForEvent(page) {
  const reached = await page.context().waitForEvent('page');
  await reached.goto('/x?x=1');
}

export async function locator_all(page) {
  const reached = await page.locator('a').all();
  await reached.goto('/x?x=1');
}

export async function locator_elementHandle(page) {
  const reached = await page.locator('a').elementHandle();
  await reached.goto('/x?x=1');
}

export async function locator_elementHandles(page) {
  const reached = await page.locator('a').elementHandles();
  await reached.goto('/x?x=1');
}

export async function locator_normalize(page) {
  const reached = await page.locator('a').normalize();
  await reached.goto('/x?x=1');
}

export async function locator_visible(page) {
  const reached = await page.locator('a').visible();
  await reached.goto('/x?x=1');
}

export async function locator_within(page) {
  const reached = await page.locator('a').within(page.locator('b'));
  await reached.goto('/x?x=1');
}

export async function unknown_childFrames(page, other) {
  const reached = await other.childFrames();
  await reached.goto('/x?x=1');
}

export async function unknown_contentFrame(page, other) {
  const reached = await other.contentFrame();
  await reached.goto('/x?x=1');
}

export async function unknown_contexts(page, other) {
  const reached = await other.contexts();
  await reached.goto('/x?x=1');
}

export async function unknown_frame(page, other) {
  const reached = await other.frame();
  await reached.goto('/x?x=1');
}

export async function unknown_frames(page, other) {
  const reached = await other.frames();
  await reached.goto('/x?x=1');
}

export async function unknown_newContext(page, other) {
  const reached = await other.newContext();
  await reached.goto('/x?x=1');
}

export async function unknown_newPage(page, other) {
  const reached = await other.newPage();
  await reached.goto('/x?x=1');
}

export async function unknown_opener(page, other) {
  const reached = await other.opener();
  await reached.goto('/x?x=1');
}

export async function unknown_ownerFrame(page, other) {
  const reached = await other.ownerFrame();
  await reached.goto('/x?x=1');
}

export async function unknown_page(page, other) {
  const reached = await other.page();
  await reached.goto('/x?x=1');
}

export async function unknown_pages(page, other) {
  const reached = await other.pages();
  await reached.goto('/x?x=1');
}

export async function unknown_parentFrame(page, other) {
  const reached = await other.parentFrame();
  await reached.goto('/x?x=1');
}

export async function page_exposeBinding(page) {
  await page.exposeBinding('a', visit);
}

export async function context_exposeBinding(page) {
  await page.context().exposeBinding('a', visit);
}

export async function unknown_element(page, other) {
  const reached = await other.element();
  await reached.goto('/x?x=1');
}
