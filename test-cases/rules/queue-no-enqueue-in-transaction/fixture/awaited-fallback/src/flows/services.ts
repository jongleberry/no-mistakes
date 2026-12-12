export declare function transaction(mode: string, work: () => Promise<void>): Promise<void>;
export declare function enqueue(job: { id: string }): void;
