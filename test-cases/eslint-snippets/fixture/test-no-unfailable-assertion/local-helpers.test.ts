import { screen as directScreen } from "@testing-library/react";
import { expect as baseExpect } from "vitest";
import { expect as localExpect, getByRole, renderWithProviders, screen } from "./test-utils";

baseExpect(screen.getByRole("button")).toBeDefined();
baseExpect(renderWithProviders(null).getByText("Saved")).toBeTruthy();
localExpect(directScreen.getByRole("button")).not.toBeNull();
localExpect.soft(directScreen.getByRole("button")).toBeDefined();
const extended = baseExpect.extend({});
extended(directScreen.getByRole("button")).toBeDefined();
baseExpect(getByRole(document.body, "button")).toBeDefined();
const { getByText } = renderWithProviders(null);
baseExpect(getByText("Saved")).toBeDefined();

baseExpect(screen.queryByRole("button")).toBeDefined();
localExpect({ present: true }).toBeDefined();
baseExpect(directScreen.getByRole("button")).toBeDefined();
