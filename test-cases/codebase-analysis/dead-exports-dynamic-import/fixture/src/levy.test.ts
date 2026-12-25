jest.mock<typeof import("./levy")>("./levy", () => ({
  levy: () => 5,
  surcharge: () => 1,
}));
