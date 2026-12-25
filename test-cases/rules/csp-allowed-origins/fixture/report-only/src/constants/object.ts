const policies = {
  reportOnly: "default-src 'self'; img-src https://next.example.com",
};

export function send(response: Response) {
  response.headers.set("Content-Security-Policy", "default-src 'self'; img-src https://cdn.example.com");
  response.headers.set("Content-Security-Policy-Report-Only", policies.reportOnly);
}
