const reportOnly = process.env.CSP_REPORT_ONLY === "1";
const header = reportOnly ? "Content-Security-Policy-Report-Only" : "Content-Security-Policy";
const policy = "default-src 'self'; img-src https://cdn.example.com";

export function send(response: Response) {
  response.headers.set(header, policy);
}
