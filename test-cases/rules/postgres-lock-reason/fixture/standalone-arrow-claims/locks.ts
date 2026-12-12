declare function takeLock(id: number): void;
declare function compute(): number;
declare function wrap(fn: () => void): () => void;

// lock-reason: prevents: duplicate claims; writer: worker retry
export const reserve = (db: number) => (id: number) => takeLock(id);
export const claim = (db: number) => (id: number) => takeLock(id); // lock-reason: prevents: duplicate claims; writer: worker retry

export const first = () => takeLock(1), other = compute(); // lock-reason: prevents: duplicate claims; writer: worker retry
export const handlers = [
  () => takeLock(1), // lock-reason: prevents: duplicate claims; writer: worker retry
].map(wrap);

export const deferred = () => takeLock(1), immediate = takeLock(2); // lock-reason: prevents: duplicate claims; writer: worker retry
