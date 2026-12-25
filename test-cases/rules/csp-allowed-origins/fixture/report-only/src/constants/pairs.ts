const REPORT_ONLY = "Content-Security-Policy-Report-Only";
const ENFORCED = "Content-Security-Policy";
export const headers = new Headers([
  [REPORT_ONLY, "default-src 'self'; img-src https://next.example.com"],
  [ENFORCED, "default-src 'self'; img-src https://cdn.example.com"],
]);
