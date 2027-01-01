test("formats first badge", () => {
  const label = "active";
  const prefix = "status:";
  const formatted = `${prefix}${label}`.toUpperCase();
  expect(formatted).toBe("STATUS:ACTIVE");
});

test("formats second badge", () => {
  const code = 42;
  const tag = "priority";
  const output = `${tag}#${code}`.trim();
  expect(output).toBe("priority#42");
});
