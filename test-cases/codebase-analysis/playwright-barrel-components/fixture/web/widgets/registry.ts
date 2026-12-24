export const register = (name: string, status: unknown) => {
  Object.assign(globalThis, { [name]: status });
};
