export function sendResponses(
  reply: { status: (code: number) => { send: (body: string) => unknown } },
  res: { send: (body: string) => unknown },
  socket: { send: (data: string) => unknown },
  producer: { send: (input: { topic: string }) => unknown },
) {
  reply.status(401).send("Authentication required");
  res.send("ok");
  socket.send("hello world");
  producer.send({ topic: "mail.welcome" });
}
