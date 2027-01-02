export const JOB = "pack";
export const OTHER = "send";
export declare function makeEnqueue(spec: { name: string }): (data: object, opts: object) => Promise<void>;
