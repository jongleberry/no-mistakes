let compat: string | false = false;
compat = 'https://preview.invalid';
const projects = [
  {
    name: 'reassigned-compat',
    testDir: 'e2e',
    baseURL: compat,
  },
  {
    name: 'reassigned-use',
    testDir: 'e2e',
    baseURL: undefined,
    use: { baseURL: compat },
  },
];

export default {
  use: {
    baseURL: 'https://root.invalid',
    testIdAttribute: 'data-root',
  },
  projects,
};
