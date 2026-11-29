import { render } from "@testing-library/react";

export { screen, getByRole } from "@testing-library/react";
export { expect } from "vitest";

export function renderWithProviders(ui: Parameters<typeof render>[0]) {
  return render(ui);
}
