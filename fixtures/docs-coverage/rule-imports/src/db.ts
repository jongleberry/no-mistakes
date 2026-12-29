type Transaction = AsyncDisposable & {
  (sql: string): Promise<void>;
  rollback(): Promise<void>;
};

export declare function beginTransaction(): Promise<Transaction>;
