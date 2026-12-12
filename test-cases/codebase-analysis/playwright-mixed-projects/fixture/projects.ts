const browser = { baseURL: "https://unused.invalid", testIdAttribute: "data-unused", use: { baseURL: "https://mixed.invalid", testIdAttribute: "data-key" } };
export const projects = [{ ...browser, name: "imported", testDir: "browser" }];
