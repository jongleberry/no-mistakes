declare function reserveJob(id: number): void;

export const reserve = (id: number) => reserveJob(id); // lock-reason: prevents: duplicate claims; writer: worker retry
