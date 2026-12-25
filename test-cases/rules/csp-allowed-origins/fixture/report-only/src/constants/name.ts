const REPORT_ONLY_HEADER = "Content-Security-Policy-Report-Only";
const NAMES = { enforced: "Content-Security-Policy", reportOnly: "Content-Security-Policy-Report-Only" } as const;

export function send(response: Response, pairs: [string, string][], list: Record<string, unknown>) {
  const local = "content-security-policy-report-only";
  response.headers.set("Content-Security-Policy", "default-src 'self'; img-src https://cdn.example.com");
  response.headers.set(REPORT_ONLY_HEADER, "default-src 'self'; img-src https://next.example.com");
  response.headers.append(NAMES.reportOnly, "default-src 'self'; img-src https://next.example.com");
  response.headers.set(local, "default-src 'self'; img-src https://next.example.com");
  pairs.push([REPORT_ONLY_HEADER, "default-src 'self'; img-src https://next.example.com"]);
  list[REPORT_ONLY_HEADER] = "default-src 'self'; img-src https://next.example.com";
  return { [REPORT_ONLY_HEADER]: "default-src 'self'; img-src https://next.example.com" };
}

export const entries = [
  { key: REPORT_ONLY_HEADER, value: "default-src 'self'; img-src https://next.example.com" },
];
