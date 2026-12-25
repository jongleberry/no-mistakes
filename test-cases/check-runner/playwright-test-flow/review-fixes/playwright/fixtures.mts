import { test as base } from '@playwright/test';

export type OrderPage = {
  id: string;
  open(): Promise<void>;
  filter(state: string): any;
  first(): any;
};

export { expect } from '@playwright/test';
export const test = base.extend<{ ordersPage: OrderPage }>({
  ordersPage: async ({}, use) => {
    await use({
      id: 'order-1',
      open: async () => {},
      filter: async () => true,
      first: async () => 'order-1',
    });
  },
});
