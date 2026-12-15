export const bundle = {
  test: {
    projects: [{ test: { name: "plain", include: ["backend/good.test.mts"] } }],
  },
};

export const grouped = {
  unit: {
    test: {
      projects: [{ test: { name: "plain", include: ["backend/good.test.mts"] } }],
    },
  },
};

export const unit = {
  name: "plain",
  include: ["backend/good.test.mts"],
};

export function makeRoot() {
  return {
    test: {
      projects: [{ test: { name: "plain", include: ["backend/good.test.mts"] } }],
    },
  };
}
