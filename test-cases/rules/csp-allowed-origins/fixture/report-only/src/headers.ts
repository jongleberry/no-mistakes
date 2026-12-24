export const headers = [
  {
    key: "Content-Security-Policy-Report-Only",
    value: "default-src 'self'; img-src 'self' https://next.example.com",
  },
  {
    key: "Content-Security-Policy",
    value: "default-src 'self'; img-src 'self' https://cdn.example.com",
  },
];

export const cspReportOnlyHeader = {
  "content-security-policy-report-only": "img-src https://next.example.com",
};

export function send(response: Response, pairs: [string, string][]) {
  response.headers.set("Content-Security-Policy-Report-Only", "img-src https://next.example.com");
  pairs.push(["Content-Security-Policy-Report-Only", "img-src https://next.example.com"]);
}

export const cdkHeaders = [
  {
    header: "Content-Security-Policy-Report-Only",
    value: "default-src 'self'; img-src https://next.example.com",
    override: true,
  },
];

export function handler(event: { response: { headers: Record<string, { value: string }> } }) {
  const headers = event.response.headers;
  headers["content-security-policy"] = { value: "img-src https://cdn.example.com" };
  headers["content-security-policy-report-only"] = { value: "img-src https://next.example.com" };
  headers["content-security-policy-report-only"].value = "img-src https://next.example.com";
  return event.response;
}
