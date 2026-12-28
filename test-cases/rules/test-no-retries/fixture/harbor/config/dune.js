export default function dune() {
  return { test: { retry: 0 } };
}

dune = () => ({ test: { retry: 2 } });
