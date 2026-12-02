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

export function observe(executor: QueryExecutor) {
  return executor("SELECT 'COMMIT'");
}
