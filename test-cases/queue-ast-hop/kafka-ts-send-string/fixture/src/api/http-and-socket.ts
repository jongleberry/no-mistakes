export function sendHttpAndSocket(
  reply: { status: (code: number) => { send: (body: string) => unknown } },
  res: { send: (body: string) => unknown },
  socket: { send: (data: string) => unknown },
) {
  reply.status(401).send("Authentication required");
  res.send("ok");
  socket.send("pong");
}
