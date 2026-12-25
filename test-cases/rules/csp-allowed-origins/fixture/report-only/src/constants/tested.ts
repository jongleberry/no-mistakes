const REPORT_ONLY_HEADER = "Content-Security-Policy-Report-Only";
const reportOnly = "default-src 'self'; img-src https://next.example.com";
let sent = "";

export function respond(log: (text: string) => void) {
  const label = reportOnly ? "with reports" : "without reports";
  reportOnly && log(label);
  sent = reportOnly;
  return new Response(label, {
    headers: {
      "Content-Security-Policy": "default-src 'self'; img-src https://cdn.example.com",
      [REPORT_ONLY_HEADER]: sent,
    },
  });
}
