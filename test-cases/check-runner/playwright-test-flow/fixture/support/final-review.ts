import { test, type Page } from "@playwright/test";

export function buildRegistrar() {
  return test;
}

export function buildRegistrarRecord() {
  return { register: test };
}

export const clickOptions = { trial: true };

export class OrderPage {
  constructor(private readonly page: Page) {}

  open() {
    const navigation = this.page.goto("/orders");
    return navigation;
  }
}
