const reportOnly = "default-src 'self'; img-src https://next.example.com";

export class PolicyHeaders {
  policy = "";

  send(response: Response) {
    this.policy = reportOnly;
    response.headers.set("Content-Security-Policy-Report-Only", reportOnly);
    response.headers.set("Content-Security-Policy", "default-src 'self'; img-src https://cdn.example.com");
  }
}
