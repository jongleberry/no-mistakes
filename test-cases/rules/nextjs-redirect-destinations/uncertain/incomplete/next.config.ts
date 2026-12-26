declare const rows: string[];

export default {
  async redirects() {
    return [
      { source: "/a", destination: "/gone", permanent: true },
      ...rows.map((row) => ({ source: row, destination: row, permanent: true })),
    ];
  },
};
