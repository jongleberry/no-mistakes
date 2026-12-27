import type { Page } from '@playwright/test';

export class Screen { constructor(readonly page: Page) {} async label() { return await this.page.title(); } }
