export function generateStaticParams() {
  return [{ id: "one" }];
}
export function GET() {
  return new Response("ok");
}
