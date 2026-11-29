import { screen as directScreen } from "@testing-library/react";
import { expect as baseExpect } from "vitest";
import defaultExpect, {
  customExpect,
  customRender,
  expect as localExpect,
  getByRole,
  makeExpect,
  renderWithProviders,
  screen,
  setup,
} from "./test-utils";
import * as testUtils from "./test-utils";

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

baseExpect(customRender(null).getByText("Saved")).toBeDefined();
const view = setup();
baseExpect(view.getByText("Saved")).toBeDefined();
const wrappedExpect = makeExpect();
wrappedExpect(directScreen.getByRole("button")).toBeDefined();
testUtils.makeExpect()(directScreen.getByRole("button")).toBeDefined();
wrappedExpect({ present: true }).toBeDefined();
const extendedLocal = localExpect.extend({});
extendedLocal(directScreen.getByRole("button")).toBeDefined();

customExpect(directScreen.getByRole("button")).toBeDefined();
defaultExpect(directScreen.getByRole("button")).toBeDefined();
customExpect(undefined).toBeDefined();
