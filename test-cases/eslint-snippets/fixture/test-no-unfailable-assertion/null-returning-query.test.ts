import { expect } from "vitest";
import { screen, within } from "@testing-library/react";

declare const rootEl: HTMLElement;
declare const maybeRootEl: HTMLElement | undefined;
declare const items: Array<{ id: number }>;
declare const cache: Map<string, string>;
declare const key: string;

// Positive cases (null-returning-query)
expect(document.querySelector("img")).toBeDefined();
expect(rootEl.querySelector(".item")).not.toBeUndefined();
expect(document.querySelectorAll("li")).toBeDefined();
expect(document.getElementById("header")).toBeDefined();
expect(rootEl.getElementsByClassName("row")).toBeDefined();
expect(rootEl.getElementsByTagName("span")).toBeDefined();
expect(document.getElementsByName("email")).toBeDefined();

const img = document.querySelector("img");
expect(img).toBeDefined();

expect(screen.queryByText("Save")).toBeDefined();
expect(screen.queryAllByText("Save")).not.toBeUndefined();

// no-mistakes-disable-next-line test-no-unfailable-assertion -- legacy DOM query smoke check
expect(document.querySelector("img")).toBeDefined();

// Near-misses (allowed)
expect(document.querySelector("img")).not.toBeNull();
expect(document.querySelector("img")).toBeTruthy();
expect(document.querySelector("img")).toBeInTheDocument();
expect(maybeRootEl?.querySelector("img")).toBeDefined();
expect(items.find((item) => item.id === 1)).toBeDefined();
expect(cache.get(key)).toBeDefined();
expect(screen.queryByText("Save")).not.toBeNull();

const localScreen = { queryByText: (_text: string): HTMLElement | undefined => undefined };
expect(localScreen.queryByText("Save")).toBeDefined();

const localDom = { querySelector: (_selector: string): HTMLElement | undefined => undefined };
expect(localDom.querySelector("img")).toBeDefined();

const customWithin = within(rootEl, {
  queryByDataId: (_el: HTMLElement, _id: string): HTMLElement | undefined => undefined,
});
expect(customWithin.queryByDataId(rootEl, "save")).toBeDefined();
