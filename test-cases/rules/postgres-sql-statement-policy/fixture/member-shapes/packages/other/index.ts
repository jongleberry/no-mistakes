export interface Client { query(sql: string): unknown }
export interface Transaction { client: Client; [Symbol.asyncDispose](): Promise<void> }
export declare function begin(): Promise<Transaction>
