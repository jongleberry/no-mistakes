export type QueryExecutor = (statement: string, bindings?: readonly unknown[]) => Promise<void>;
export declare const query: QueryExecutor;
export declare function runWithTransaction(callback: (executor: QueryExecutor) => Promise<void>): Promise<void>;
