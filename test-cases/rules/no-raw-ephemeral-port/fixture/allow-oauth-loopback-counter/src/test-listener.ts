export function startTestListener(server: {
  listen: (port: number) => void;
}) {
  server.listen(0);
}
