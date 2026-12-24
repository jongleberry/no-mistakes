const port = "http://web:4000";
const deployed = process.env.PREVIEW_URL || port;

export default {
  testDir: "e2e",
  projects: [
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
    { name: "nothing-written", use: { baseURL: process.env.BASE_URL } },
  ],
};
