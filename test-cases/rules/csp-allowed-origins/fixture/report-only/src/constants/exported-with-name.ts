import { REPORT_ONLY } from "./names";

export const policy = "default-src 'self'; img-src https://cdn.example.com";

export function send(response: Response) {
  response.headers.set(REPORT_ONLY, policy);
}
