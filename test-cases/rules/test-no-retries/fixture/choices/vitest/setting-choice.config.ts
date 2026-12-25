const { env } = process;

export default env.CI ? { test: { retry: env.NIGHTLY ? 3 : 0 } } : { test: { retry: 0 } };
