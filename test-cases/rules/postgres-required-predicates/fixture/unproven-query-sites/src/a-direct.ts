export function direct(context: { db: { query(text: string): unknown } }) {
  context.db["query"]("SELECT id FROM users");
}
