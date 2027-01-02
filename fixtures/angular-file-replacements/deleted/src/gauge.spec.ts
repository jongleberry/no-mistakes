import { gauge } from "./gauge";

it("reads the gauge", () => {
  expect(gauge()).toBeTruthy();
});
