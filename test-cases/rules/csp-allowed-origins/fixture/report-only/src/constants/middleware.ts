export function middleware(request: Request, response: Response) {
  const nonce = request.headers.get("x-nonce");
  const enforced = "default-src 'self'; img-src https://cdn.example.com";
  const reportOnly = `
    default-src 'self';
    script-src 'nonce-${nonce}';
    img-src https://next.example.com;
  `;
  const reportOnlyValue = reportOnly.replace(/\s{2,}/g, " ").trim();
  if (reportOnlyValue) {
    response.headers.set("Content-Security-Policy-Report-Only", reportOnlyValue);
  }
  response.headers.set("Content-Security-Policy", enforced);
  return response;
}
