import { expect, test } from "vitest";
import { screen } from "@testing-library/dom";

test("save", () => {
  document.body.innerHTML = "<button>Save</button>";
  expect(screen.getByText(/* button label */ "Save")).toBeDefined();
  expect(document.title).toBe("");
});
