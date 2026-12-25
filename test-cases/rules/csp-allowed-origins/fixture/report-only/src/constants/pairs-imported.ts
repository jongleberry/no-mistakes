import { ENFORCED, REPORT_ONLY } from "./names";

const enforced = "default-src 'self'; img-src https://cdn.example.com";
const next = "default-src 'self'; img-src https://next.example.com";

export const headers = new Headers([
  [REPORT_ONLY, next],
  [ENFORCED, enforced],
]);
