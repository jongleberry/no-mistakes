const plain = { test: { name: "plain", include: ["backend/good.test.mts"] } };
const mocks = { test: { name: "mocks", include: ["backend/good.mock.test.mts"] } };
const override = {
  test: {
    projects: process.env.CI ? [plain, mocks] : [plain],
  },
};
export default {
  test: {
    projects: [plain],
  },
  ...override,
};
