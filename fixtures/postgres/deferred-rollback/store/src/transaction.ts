export type TxExecutor = (sql: string | { text: string }) => Promise<void>;
