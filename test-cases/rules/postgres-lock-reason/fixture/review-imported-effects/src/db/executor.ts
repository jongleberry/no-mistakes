export type TransactionQuery = (sql: string) => Promise<unknown>;

type Transaction = {
  query: TransactionQuery;
  commit(): Promise<void>;
  rollback(): Promise<void>;
};

type Options = { isolationLevel: string };

export declare function beginTransaction(options: Options): Promise<Transaction>;
export declare function beginTransaction(
  callback: (tx: Transaction) => Promise<void>,
  options: Options,
): Promise<void>;
