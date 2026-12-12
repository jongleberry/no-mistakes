declare function takeLock(id: number): void;

export const handlers = [
  // lock-reason: prevents: duplicate claims; writer: worker retry
  (id: number) => takeLock(id),
  (id: number) => takeLock(id),
  /* lock-reason: prevents: duplicate claims; writer: worker retry */ (id: number) => takeLock(id), (id: number) => takeLock(id),
];

// lock-reason: prevents: duplicate claims; writer: worker retry
export default (id: number) => takeLock(id);

export const mixed = (id: number) => [
  takeLock(id), // lock-reason: prevents: duplicate claims; writer: worker retry
  () => takeLock(id),
  takeLock(id), /* lock-reason: prevents: duplicate claims; writer: worker retry */
  () => takeLock(id),
];
