const ci = !!process.env.CI;

export default ci ? { test: { retry: 0 } } : { test: { retry: ci ? 3 : 0 } };
