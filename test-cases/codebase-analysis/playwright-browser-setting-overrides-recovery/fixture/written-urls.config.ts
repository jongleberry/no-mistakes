const port = "http://web:4000";
const deployed = process.env.PREVIEW_URL || port;
const localUse = {
  baseURL: process.env.BASE_URL ?? "https://shop.example.com",
  extraHTTPHeaders: { Referer: "https://partner.example.com/" },
};

export default {
  testDir: "e2e",
  projects: [
    { use: { baseURL: "https://shop.example.com" }, ...(process.env.CI && { use: { baseURL: port } }), name: "prior-use", testDir: "e2e" },
    { baseURL: "https://shop.example.com", ...(process.env.CI && { baseURL: port }), name: "prior-direct", testDir: "e2e" },
    { use: localUse, ...(process.env.CI && { use: { baseURL: port } }), name: "prior-unknown", testDir: "e2e" },
    { name: "fallback", use: { baseURL: process.env.BASE_URL ?? "https://shop.example.com" } },
    { name: "template", use: { baseURL: process.env.BASE_URL ?? `https://shop.example.com` } },
    { name: "local-names", use: { baseURL: process.env.BASE_URL ?? deployed } },
    {
      name: "whole-use",
      use: process.env.CI
        ? { baseURL: "https://staging.example.com" }
        : { baseURL: "http://localhost:3000" },
    },
    { name: "helper", use: { ...withUrl("https://shop.example.com") } },
    { name: "direct", baseURL: process.env.BASE_URL ?? "https://shop.example.com" },
    {
      name: "other-setting",
      use: {
        ...withUrl("https://shop.example.com"),
        ...(process.env.CI && { extraHTTPHeaders: { Referer: "https://ci.example.com/" } }),
        extraHTTPHeaders: { Referer: "https://partner.example.com/" },
      },
    },
    {
      name: "hidden-literal",
      use: { baseURL: "https://shop.example.com", ...makeOverrides() },
    },
    {
      name: "method",
      use: {
        get baseURL() {
          return process.env.BASE_URL ?? "https://shop.example.com";
        },
        proxy: { server: "http://proxy.example.com:8080" },
      },
    },
    {
      name: "local-use",
      use: (process.env.CI ? null : makeUse("http://web:4000")) || localUse,
    },
    {
      name: "path-in-template",
      use: { baseURL: `https://shop.example.com/${process.env.LOCALE}` },
    },
    {
      name: "host-in-template",
      use: { baseURL: `https://shop.example.com${process.env.SUFFIX}/` },
    },
    { name: "nothing-written", use: { baseURL: process.env.BASE_URL } },
    {
      ...(process.env.CI && { use: { baseURL: "https://ci-spread.example.com" } }),
      name: "spread-whole-use",
      testDir: "e2e",
    },
    {
      ...(process.env.CI && { baseURL: "https://direct-spread.example.com" }),
      name: "spread-direct",
      testDir: "e2e",
    },
    {
      ...(process.env.CI && { use: localUse }),
      name: "spread-use-aliased",
      testDir: "e2e",
    },
    {
      ...(hasCI() && { baseURL: "https://direct-ci.example.com" }),
      name: "spread-direct-nonpure",
      testDir: "e2e",
    },
    {
      ...(process.env.CI && { use: { baseURL: "https://ci-one.example.com" } }),
      ...(process.env.PREVIEW && { use: { baseURL: "https://ci-two.example.com" } }),
      name: "spread-two-uses",
      testDir: "e2e",
    },
  ],
};
