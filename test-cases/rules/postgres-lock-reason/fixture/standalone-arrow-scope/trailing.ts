declare function takeLock(id: number): void;

export const handlers = [
  (id: number) => takeLock(id), (id: number) => takeLock(id) /* lock-reason: prevents: duplicate claims; writer: worker retry */,
];

export const reserve = (id: number) => takeLock(id); // lock-reason: prevents: duplicate claims; writer: worker retry

export const immediateAndDeferred = (id: number) => {
  // lock-reason: prevents: duplicate claims; writer: worker retry
  return [takeLock(id), () => takeLock(id)];
};

export const first = (id: number) => /* lock-reason: prevents: duplicate claims; writer: worker retry */ takeLock(id), second = (id: number) => takeLock(id);
