import { ratesTotal } from "./rates-total";

jest.mock("./rates", () => ({
  ...jest.requireActual<typeof import("./rates")>("./rates"),
  fetchRate: async () => 5,
}));

test("total", async () => {
  expect(await ratesTotal()).toBe(10);
});
