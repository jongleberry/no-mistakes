const reportOnly = "default-src 'self'; img-src https://next.example.com";

const buildPolicy = () => {
  return reportOnly;
};
function currentPolicy() {
  return reportOnly;
}

export function send(response: Response) {
  response.headers.set("Content-Security-Policy-Report-Only", buildPolicy());
  response.headers.set("Content-Security-Policy-Report-Only", currentPolicy());
  response.headers.set("Content-Security-Policy", "default-src 'self'; img-src https://cdn.example.com");
}
