import { buoy } from "./buoy";

it("floats", () => {
  expect(buoy()).toBeGreaterThan(0);
});
