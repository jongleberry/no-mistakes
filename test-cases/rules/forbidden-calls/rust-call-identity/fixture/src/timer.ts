export function schedule() {
  setTimeout(() => {}, 10);
}

export function local(setTimeout: () => void) {
  setTimeout();
}
