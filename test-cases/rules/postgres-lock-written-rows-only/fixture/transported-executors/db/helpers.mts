type QueryExecutor = (statement: string | object, bindings?: readonly unknown[]) => Promise<void>;
export type QueryOptions = { query?: QueryExecutor };
export declare const query: QueryExecutor;
export declare function sql(parts: TemplateStringsArray, ...values: unknown[]): object;
export declare function write(statement: string | object, options: QueryOptions): Promise<void>;
export declare function runWithTransaction(callback: (executor: QueryExecutor) => Promise<void>): Promise<void>;
export declare function opaqueExecutor(executor: unknown): Promise<void>;

export function ignoreExecutor(_executor: unknown) {
  return true;
}

export function finishTransaction(executor: QueryExecutor) {
  return executor('COMMIT WORK');
}

export async function observe(executor: QueryExecutor) {
  await executor("SELECT 'COMMIT'");
  await executor("PREPARE prepared_read AS SELECT id FROM items");
}

export function prepareTransaction(executor: QueryExecutor) {
  return executor("PREPARE TRANSACTION 'sample'");
}

export async function writeAcrossCommit(executor: QueryExecutor) {
  await executor('SELECT id FROM items WHERE id = 7 FOR UPDATE');
  await executor('COMMIT');
  await executor('UPDATE items SET active = true WHERE id = 7');
  await executor('SELECT id FROM items WHERE id = 7 FOR UPDATE');
}

export async function lockAcrossCommit(finish: QueryExecutor, lock: QueryExecutor) {
  await lock('SELECT id FROM items WHERE id = 12 FOR UPDATE');
  await finish('COMMIT');
  await lock('SELECT id FROM items WHERE id = 13 FOR UPDATE');
}
