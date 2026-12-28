import { expect, test, it } from "vitest";
import { screen, waitFor } from "@testing-library/react";

function declared() {
  expect(screen.getByText("Save")).toBeDefined();
}
const local = () => {
  expect(screen.getByText("Save")).toBeDefined();
};
class Checks {
  method() {
    expect(screen.getByText("Save")).toBeDefined();
  }
  field = () => {
    expect(screen.getByText("Save")).toBeDefined();
  };
  static field = () => {
    expect(screen.getByText("Save")).toBeDefined();
  };
}
let assigned;
assigned = () => {
  expect(screen.getByText("Save")).toBeDefined();
};
const h = {} as { check: () => void };
h.check = () => {
  expect(screen.getByText("Save")).toBeDefined();
};
const wrap = (fn: () => void) => fn;
const wrapped = wrap(() => {
  expect(screen.getByText("Save")).toBeDefined();
});

test("helpers", () => {
  expect.assertions(8);
  declared();
  local();
  new Checks().method();
  new Checks().field();
  Checks.field();
  assigned();
  h.check();
  wrapped();
});

export function exposed() {
  expect(screen.getByText("Save")).toBeDefined();
}
export const exported = () => {
  expect(screen.getByText("Save")).toBeDefined();
};
export default () => {
  expect(screen.getByText("Save")).toBeDefined();
};

it("uncounted", async () => {
  expect(screen.getByText("Save")).toBeDefined();
  [1].forEach(() => {
    expect(screen.getByText("Save")).toBeDefined();
  });
  await waitFor(() => {
    expect(screen.getByText("Save")).toBeDefined();
  });
});

test("direct", () => {
  expect(screen.getByText("Save")).toBeDefined();
});
