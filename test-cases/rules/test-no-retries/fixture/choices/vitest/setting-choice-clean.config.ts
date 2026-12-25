const ci = !!process.env.CI;

export default ci ? { test: { retry: ci ? 0 : 3 } } : { test: { retry: 0 } };
