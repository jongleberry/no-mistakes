import type { Page } from "@playwright/test";

export declare const externalPage: Page;
export const externalLocator = (page: Page) => page.getByTestId("save");
