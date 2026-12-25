const REPORT_ONLY_HEADER = "Content-Security-Policy-Report-Only";
const ENFORCED_HEADER = "Content-Security-Policy";
const reportOnly = ["default-src 'self'", "img-src https://next.example.com"];
const enforced = "default-src 'self'; img-src https://cdn.example.com";

export const headers = [
  { key: ENFORCED_HEADER, value: enforced },
  { key: REPORT_ONLY_HEADER, value: reportOnly.join("; ") },
];
