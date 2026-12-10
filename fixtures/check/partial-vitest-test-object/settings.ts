// no-mistakes-disable-file vitest-project-policy: settings come from the environment
export const settings = JSON.parse(process.env.WIDGET_TEST_SETTINGS ?? '{}');
