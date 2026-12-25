const policy = "default-src 'self'; img-src https://next.example.com";

export function send(response: Response, name: string) {
  response.headers.set(name, policy);
  response.headers.set("Content-Security-Policy", "default-src 'self'; img-src https://cdn.example.com");
}
