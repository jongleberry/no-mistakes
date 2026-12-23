import { test } from '@playwright/test';
import {
  page_locator,
  locator_locator,
  frame_locator,
  page_getByAltText,
  locator_getByAltText,
  frame_getByAltText,
  page_getByLabel,
  locator_getByLabel,
  frame_getByLabel,
  page_getByPlaceholder,
  locator_getByPlaceholder,
  frame_getByPlaceholder,
  page_getByRole,
  locator_getByRole,
  frame_getByRole,
  page_getByTestId,
  locator_getByTestId,
  frame_getByTestId,
  page_getByText,
  locator_getByText,
  frame_getByText,
  page_getByTitle,
  locator_getByTitle,
  frame_getByTitle,
  page_frameLocator,
  locator_frameLocator,
  frame_frameLocator,
  locator_first,
  frame_first,
  locator_last,
  frame_last,
  locator_nth,
  frame_nth,
  frame_owner,
  locator_filter,
  locator_describe,
  locator_and,
  locator_or,
  locator_contentFrame,
  locator_page,
  page_context,
  page_popup,
  page_event_close,
  page_event_crash,
  page_event_domcontentloaded,
  page_event_load,
  page_event_frameattached,
  page_event_framedetached,
  page_event_framenavigated,
  page_one_match,
  page_all_matches,
  page_addScriptTag,
  page_addStyleTag,
  page_frame,
  page_frames,
  page_getByRef,
  page_mainFrame,
  page_opener,
  page_pickLocator,
  page_waitForSelector,
  page_addLocatorHandler,
  page_on,
  context_on,
  page_once,
  context_once,
  page_addListener,
  context_addListener,
  page_prependListener,
  context_prependListener,
  page_listener_arrow,
  context_listener_arrow,
  context_newPage,
  context_pages,
  context_backgroundPages,
  context_browser,
  context_waitForEvent,
  locator_all,
  locator_elementHandle,
  locator_elementHandles,
  locator_normalize,
  locator_visible,
  locator_within,
  unknown_childFrames,
  unknown_contentFrame,
  unknown_contexts,
  unknown_frame,
  unknown_frames,
  unknown_newContext,
  unknown_newPage,
  unknown_opener,
  unknown_ownerFrame,
  unknown_page,
  unknown_pages,
  unknown_parentFrame,
  page_exposeBinding,
  context_exposeBinding,
  unknown_element,
} from '../helpers/handles';

test('Page.locator', async ({ page }) => {
  await page_locator(page);
});

test('Locator.locator', async ({ page }) => {
  await locator_locator(page);
});

test('FrameLocator.locator', async ({ page }) => {
  await frame_locator(page);
});

test('Page.getByAltText', async ({ page }) => {
  await page_getByAltText(page);
});

test('Locator.getByAltText', async ({ page }) => {
  await locator_getByAltText(page);
});

test('FrameLocator.getByAltText', async ({ page }) => {
  await frame_getByAltText(page);
});

test('Page.getByLabel', async ({ page }) => {
  await page_getByLabel(page);
});

test('Locator.getByLabel', async ({ page }) => {
  await locator_getByLabel(page);
});

test('FrameLocator.getByLabel', async ({ page }) => {
  await frame_getByLabel(page);
});

test('Page.getByPlaceholder', async ({ page }) => {
  await page_getByPlaceholder(page);
});

test('Locator.getByPlaceholder', async ({ page }) => {
  await locator_getByPlaceholder(page);
});

test('FrameLocator.getByPlaceholder', async ({ page }) => {
  await frame_getByPlaceholder(page);
});

test('Page.getByRole', async ({ page }) => {
  await page_getByRole(page);
});

test('Locator.getByRole', async ({ page }) => {
  await locator_getByRole(page);
});

test('FrameLocator.getByRole', async ({ page }) => {
  await frame_getByRole(page);
});

test('Page.getByTestId', async ({ page }) => {
  await page_getByTestId(page);
});

test('Locator.getByTestId', async ({ page }) => {
  await locator_getByTestId(page);
});

test('FrameLocator.getByTestId', async ({ page }) => {
  await frame_getByTestId(page);
});

test('Page.getByText', async ({ page }) => {
  await page_getByText(page);
});

test('Locator.getByText', async ({ page }) => {
  await locator_getByText(page);
});

test('FrameLocator.getByText', async ({ page }) => {
  await frame_getByText(page);
});

test('Page.getByTitle', async ({ page }) => {
  await page_getByTitle(page);
});

test('Locator.getByTitle', async ({ page }) => {
  await locator_getByTitle(page);
});

test('FrameLocator.getByTitle', async ({ page }) => {
  await frame_getByTitle(page);
});

test('Page.frameLocator', async ({ page }) => {
  await page_frameLocator(page);
});

test('Locator.frameLocator', async ({ page }) => {
  await locator_frameLocator(page);
});

test('FrameLocator.frameLocator', async ({ page }) => {
  await frame_frameLocator(page);
});

test('Locator.first', async ({ page }) => {
  await locator_first(page);
});

test('FrameLocator.first', async ({ page }) => {
  await frame_first(page);
});

test('Locator.last', async ({ page }) => {
  await locator_last(page);
});

test('FrameLocator.last', async ({ page }) => {
  await frame_last(page);
});

test('Locator.nth', async ({ page }) => {
  await locator_nth(page);
});

test('FrameLocator.nth', async ({ page }) => {
  await frame_nth(page);
});

test('FrameLocator.owner', async ({ page }) => {
  await frame_owner(page);
});

test('Locator.filter', async ({ page }) => {
  await locator_filter(page);
});

test('Locator.describe', async ({ page }) => {
  await locator_describe(page);
});

test('Locator.and', async ({ page }) => {
  await locator_and(page);
});

test('Locator.or', async ({ page }) => {
  await locator_or(page);
});

test('Locator.contentFrame', async ({ page }) => {
  await locator_contentFrame(page);
});

test('Locator.page', async ({ page }) => {
  await locator_page(page);
});

test('Page.context', async ({ page }) => {
  await page_context(page);
});

test('Page.waitForEvent popup', async ({ page }) => {
  await page_popup(page);
});

test('Page.waitForEvent close', async ({ page }) => {
  await page_event_close(page);
});

test('Page.waitForEvent crash', async ({ page }) => {
  await page_event_crash(page);
});

test('Page.waitForEvent domcontentloaded', async ({ page }) => {
  await page_event_domcontentloaded(page);
});

test('Page.waitForEvent load', async ({ page }) => {
  await page_event_load(page);
});

test('Page.waitForEvent frameattached', async ({ page }) => {
  await page_event_frameattached(page);
});

test('Page.waitForEvent framedetached', async ({ page }) => {
  await page_event_framedetached(page);
});

test('Page.waitForEvent framenavigated', async ({ page }) => {
  await page_event_framenavigated(page);
});

test('Page.$', async ({ page }) => {
  await page_one_match(page);
});

test('Page.$$', async ({ page }) => {
  await page_all_matches(page);
});

test('Page.addScriptTag', async ({ page }) => {
  await page_addScriptTag(page);
});

test('Page.addStyleTag', async ({ page }) => {
  await page_addStyleTag(page);
});

test('Page.frame', async ({ page }) => {
  await page_frame(page);
});

test('Page.frames', async ({ page }) => {
  await page_frames(page);
});

test('Page.getByRef', async ({ page }) => {
  await page_getByRef(page);
});

test('Page.mainFrame', async ({ page }) => {
  await page_mainFrame(page);
});

test('Page.opener', async ({ page }) => {
  await page_opener(page);
});

test('Page.pickLocator', async ({ page }) => {
  await page_pickLocator(page);
});

test('Page.waitForSelector', async ({ page }) => {
  await page_waitForSelector(page);
});

test('Page.addLocatorHandler', async ({ page }) => {
  await page_addLocatorHandler(page);
});

test('Page.on', async ({ page }) => {
  await page_on(page);
});

test('BrowserContext.on', async ({ page }) => {
  await context_on(page);
});

test('Page.once', async ({ page }) => {
  await page_once(page);
});

test('BrowserContext.once', async ({ page }) => {
  await context_once(page);
});

test('Page.addListener', async ({ page }) => {
  await page_addListener(page);
});

test('BrowserContext.addListener', async ({ page }) => {
  await context_addListener(page);
});

test('Page.prependListener', async ({ page }) => {
  await page_prependListener(page);
});

test('BrowserContext.prependListener', async ({ page }) => {
  await context_prependListener(page);
});

test('Page.on with an arrow listener', async ({ page }) => {
  await page_listener_arrow(page);
});

test('BrowserContext.on with an arrow listener', async ({ page }) => {
  await context_listener_arrow(page);
});

test('BrowserContext.newPage', async ({ page }) => {
  await context_newPage(page);
});

test('BrowserContext.pages', async ({ page }) => {
  await context_pages(page);
});

test('BrowserContext.backgroundPages', async ({ page }) => {
  await context_backgroundPages(page);
});

test('BrowserContext.browser', async ({ page }) => {
  await context_browser(page);
});

test('BrowserContext.waitForEvent', async ({ page }) => {
  await context_waitForEvent(page);
});

test('Locator.all', async ({ page }) => {
  await locator_all(page);
});

test('Locator.elementHandle', async ({ page }) => {
  await locator_elementHandle(page);
});

test('Locator.elementHandles', async ({ page }) => {
  await locator_elementHandles(page);
});

test('Locator.normalize', async ({ page }) => {
  await locator_normalize(page);
});

test('Locator.visible', async ({ page }) => {
  await locator_visible(page);
});

test('Locator.within', async ({ page }) => {
  await locator_within(page);
});

test('childFrames() on an untracked value', async ({ page, browser }) => {
  await unknown_childFrames(page, browser);
});

test('contentFrame() on an untracked value', async ({ page, browser }) => {
  await unknown_contentFrame(page, browser);
});

test('contexts() on an untracked value', async ({ page, browser }) => {
  await unknown_contexts(page, browser);
});

test('frame() on an untracked value', async ({ page, browser }) => {
  await unknown_frame(page, browser);
});

test('frames() on an untracked value', async ({ page, browser }) => {
  await unknown_frames(page, browser);
});

test('newContext() on an untracked value', async ({ page, browser }) => {
  await unknown_newContext(page, browser);
});

test('newPage() on an untracked value', async ({ page, browser }) => {
  await unknown_newPage(page, browser);
});

test('opener() on an untracked value', async ({ page, browser }) => {
  await unknown_opener(page, browser);
});

test('ownerFrame() on an untracked value', async ({ page, browser }) => {
  await unknown_ownerFrame(page, browser);
});

test('page() on an untracked value', async ({ page, browser }) => {
  await unknown_page(page, browser);
});

test('pages() on an untracked value', async ({ page, browser }) => {
  await unknown_pages(page, browser);
});

test('parentFrame() on an untracked value', async ({ page, browser }) => {
  await unknown_parentFrame(page, browser);
});

test('Page.exposeBinding', async ({ page }) => {
  await page_exposeBinding(page);
});

test('BrowserContext.exposeBinding', async ({ page }) => {
  await context_exposeBinding(page);
});

test('element() on an untracked value', async ({ page, browser }) => {
  await unknown_element(page, browser);
});
