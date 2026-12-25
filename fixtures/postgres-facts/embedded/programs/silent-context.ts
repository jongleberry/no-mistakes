import { type SQLStatement } from "sql-template-strings";

declare const logger: { debug(...values: unknown[]): void };
type Context = { requestId: string };

export function logWithContext(statement: SQLStatement, context: Context) {
  logger.debug({ requestId: context.requestId, text: statement.text });
}

export function logUnion(statement: SQLStatement | string) {
  logger.debug(statement.text);
}

export function logTextShape(statement: { text: string }) {
  logger.debug(statement.text);
}

export function logEntryWithContext({ statement, context }: { statement: SQLStatement; context: Context }) {
  logger.debug(context.requestId, statement.text);
}

export async function logWithContextAsync(statement: SQLStatement, context: Context) {
  await logger.debug({ requestId: context.requestId, text: statement.text });
}

export function callContextMethod(statement: SQLStatement, writer: { flush(text: string): void }) {
  writer.flush(statement.text);
}

export function logLocalFromContext(statement: SQLStatement, context: Context) {
  const { requestId } = context;
  logger.debug(requestId, statement.text);
}
