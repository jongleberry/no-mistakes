export function choose(input) {
  if (input === "a b") return class { read() { return 1; } };
  if (input === "ab") return class { read() { return 1; } };
  if (/a b/.test(input)) return class { read() { return 1; } };
  if (/ab/.test(input)) return class { read() { return 1; } };
  if (input === `a b`) return class { read() { return 1; } };
  if (input === `ab`) return class { read() { return 1; } };
}
