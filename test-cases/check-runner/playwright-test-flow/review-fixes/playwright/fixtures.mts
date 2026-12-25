import { test as base } from '@playwright/test';

export type OrderPage = { id: string; open(): Promise<void> };

export { expect } from '@playwright/test';
export const test = base.extend<{ ordersPage: OrderPage }>({
  ordersPage: async ({}, use) => {
    await use({ id: 'order-1', open: async () => {} });
  },
});
