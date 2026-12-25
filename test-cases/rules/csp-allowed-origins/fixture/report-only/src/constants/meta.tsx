const policy = "default-src 'self'; img-src https://cdn.example.com";

export function send(response: Response) {
  response.headers.set("Content-Security-Policy-Report-Only", policy);
}

export const tag = <meta httpEquiv="Content-Security-Policy" content={policy} />;
