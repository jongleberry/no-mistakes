interface Database {
  name: string;
}

declare function pendingOrders(db: Database, limit: number): Promise<{ id: string }[]>;

declare module "bullmq" {
  export class Queue {
    constructor(name: string);
    add(name: string, data: { id: string }): Promise<void>;
    getJob(id: string): Promise<
      | { getState(): Promise<string>; retry(): Promise<void> }
      | undefined
    >;
  }
}

declare module "@acme/db" {
  export function write(sql: string): Promise<void>;
  export function getClient(): Promise<{
    query(sql: string, values?: number[]): Promise<void>;
  }>;
}
