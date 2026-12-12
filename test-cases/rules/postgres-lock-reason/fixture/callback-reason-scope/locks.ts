declare function takeLock(...args: unknown[]): void;

export function nested(id: number) {
  takeLock(() => {
    work();
    // lock-reason: prevents: duplicate claims; writer: worker retry
    takeLock(id);
  });
  takeLock(() => /* lock-reason: prevents: duplicate claims; writer: worker retry */ takeLock(id));
}

function work() {}
