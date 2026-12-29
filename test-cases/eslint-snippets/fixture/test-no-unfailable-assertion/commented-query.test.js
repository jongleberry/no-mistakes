import { expect, test } from "vitest";
import { screen } from "@testing-library/dom";

test("save", () => {
  document.body.innerHTML = "<button>Save</button>";
  expect(screen.getByText("Save"))
    // A missing button throws before the matcher runs.
    .toBeDefined();
});
