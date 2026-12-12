declare function takeLock(...args: unknown[]): void;

export function sameLine(id: number) {
  takeLock(() => { work(); }, /* lock-reason: prevents: duplicate claims; writer: worker retry */ id);
}

export function multiline(id: number) {
  takeLock(() => {
    work();
  }, /* lock-reason: prevents: duplicate claims; writer: worker retry */ id);
}

export function adjacent(id: number) {
  takeLock(() => { work(); }, id); takeLock(/* lock-reason: prevents: duplicate claims; writer: worker retry */ id);
}

function work() {}
