import { test as base } from "@playwright/test";

export const test = base.extend({});
export const popupEvent = "popup";
export async function buildRegistrar() {
  return test;
}
export async function confirmPopup(_popup: unknown) {}
export class Dialog {
  constructor(private readonly popup: unknown) {}
  async confirm() {
    void this.popup;
  }
}
