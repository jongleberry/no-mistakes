export function sendHttpReply(
  reply: { status: (code: number) => { send: (body: string) => unknown } },
) {
  return reply.status(401).send("Authentication required");
}
