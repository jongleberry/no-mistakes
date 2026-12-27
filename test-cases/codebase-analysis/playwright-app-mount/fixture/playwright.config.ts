export default {
  testDir: './specs',
  projects: [
    { name: 'mounted', use: { baseURL: 'https://example.org/docs/' } },
    { name: 'nested', use: { baseURL: 'https://example.org/docs/photo/' } },
  ],
}
