function reportOnlyPolicy() {
  return "default-src 'self'; img-src https://next.example.com";
}
const shortPolicy = () => "default-src 'self'; img-src https://next.example.com";
let late = "";
late = "default-src 'self'; img-src https://next.example.com";

export function send(response: Response) {
  response.headers.set("Content-Security-Policy-Report-Only", reportOnlyPolicy());
  response.headers.set("Content-Security-Policy-Report-Only", shortPolicy());
  response.headers.set("Content-Security-Policy-Report-Only", late);
  response.headers.set("Content-Security-Policy", "default-src 'self'; img-src https://cdn.example.com");
}
