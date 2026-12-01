import { render } from "@testing-library/react";
import { expect as baseExpect } from "vitest";

export { screen, getByRole } from "@testing-library/react";
export { expect } from "vitest";

export function renderWithProviders(ui: Parameters<typeof render>[0]) {
  return render(ui);
}

export function customRender(ui: Parameters<typeof render>[0]) {
  return render(ui);
}

export function setup() {
  return render(null);
}

export function makeExpect() {
  return baseExpect;
}

export const customExpect = baseExpect;
export default baseExpect;
