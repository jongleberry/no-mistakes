test.setTimeout(60000);
const slow = test.slow;
slow();
const { configure } = fixture.describe;
configure({ timeout: 60000 });
configure({ mode: 'parallel' });

export function wrapped(test: TestType) {
  const { setTimeout: deadline } = test;
  deadline(1000);
  test.slow(false);
}
clock.setTimeout(60000);
