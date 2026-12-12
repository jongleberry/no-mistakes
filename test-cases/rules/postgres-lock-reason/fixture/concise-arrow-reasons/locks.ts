declare function takeLock(...args: unknown[]): void;
declare function run(...args: unknown[]): void;

export function trailingReasons(id: number) {
  run(() => takeLock(id) /* lock-reason: prevents: duplicate claims; writer: worker retry */);
  run(() => takeLock(id) // lock-reason: prevents: duplicate claims; writer: worker retry
  );

  takeLock(
    () => takeLock(id) /* lock-reason: prevents: duplicate claims; writer: worker retry */,
    id,
  );
  takeLock(
    () => takeLock(id), /* lock-reason: prevents: duplicate claims; writer: worker retry */
    id,
  );
  takeLock(() => {} /* lock-reason: prevents: duplicate claims; writer: worker retry */, id);
}
