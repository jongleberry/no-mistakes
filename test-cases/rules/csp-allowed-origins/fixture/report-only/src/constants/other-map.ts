const REPORT_ONLY_HEADER = "Content-Security-Policy-Report-Only";
const byRoute = new Map<string, string>();

export function register(route: string, response: Response) {
  byRoute.set(route, "default-src 'self'; img-src https://cdn.example.com");
  response.headers.set(REPORT_ONLY_HEADER, "default-src 'self'; img-src https://next.example.com");
}
