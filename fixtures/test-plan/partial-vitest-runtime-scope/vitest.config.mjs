const extra = JSON.parse(process.env.EXTRA);
export default {
  test: {
    globals: true,
    projects: [
      { root: "./owner", test: { name: "owner", include: ["known/*.test.js", extra[0]], exclude: ["skip/**"] } },
      { root: "./sibling", test: { name: "sibling", include: ["known/*.test.js"] } },
    ],
  },
};
