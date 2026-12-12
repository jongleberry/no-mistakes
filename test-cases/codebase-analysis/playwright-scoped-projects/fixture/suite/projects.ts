function external(_options: object) {
  return { baseURL: "https://remote.invalid" };
}

export const projects = [
  {
    name: "browser",
    testDir: "browser",
    use: { baseURL: "https://store.invalid" as const, testIdAttribute: "data-key" as const },
  },
  {
    name: "remote",
    testDir: "remote",
    use: external({ baseURL: "https://ignored.invalid" }),
  },
  { name: "defaults", testDir: "inherited", use: undefined },
  { name: "partial", testDir: "inherited", use: { baseURL: undefined } },
];
