import { ENFORCED, REPORT_ONLY } from "./names";

export const headers = [
  { key: REPORT_ONLY, value: "default-src 'self'; img-src https://next.example.com" },
  { key: ENFORCED, value: "default-src 'self'; img-src https://cdn.example.com" },
];
