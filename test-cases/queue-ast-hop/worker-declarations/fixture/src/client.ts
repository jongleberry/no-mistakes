export declare const client: {
  Worker: new (name: string, processor: unknown) => unknown;
};

export declare function dispatch(job: unknown): Promise<void>;

export declare function observe(operation: Promise<void>): Promise<void>;
