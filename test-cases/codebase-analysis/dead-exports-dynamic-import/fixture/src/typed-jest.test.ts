jest.mock("./price", () => ({
  ...jest.requireActual<typeof import("./price")>("./price"),
  price: () => 5,
}));
