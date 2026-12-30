export function replyUnauthorized(
  reply: { status: (code: number) => { send: (body: string) => unknown } },
  socket: { send: (data: string) => unknown },
) {
  socket.send("pong");
  return reply.status(401).send("Authentication required");
}
