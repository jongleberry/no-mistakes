import { loadShape } from "../shared/load";

test("shape", () => {
  expect(loadShape(require).sides).toBe(4);
});
