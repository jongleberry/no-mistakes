export function reef() {
  return { test: { retry: 0 } };
}

reef = () => ({ test: { retry: 2 } });
