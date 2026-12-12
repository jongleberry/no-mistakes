declare function takeLock(id: number): void;

export const handlers = [
  (id: number) => /* lock-reason: prevents: duplicate claims; writer: worker retry */ takeLock(id), (id: number) => takeLock(id),
];
