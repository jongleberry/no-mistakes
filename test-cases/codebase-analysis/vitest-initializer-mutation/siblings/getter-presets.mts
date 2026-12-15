export const getterRootPreset = {
  get inject() {
    return true;
  },
  test: {
    projects: [{ test: { name: "plain", include: ["backend/good.test.mts"] } }],
  },
};

export const methodRootPreset = {
  helper() {
    return 1;
  },
  test: {
    projects: [{ test: { name: "plain", include: ["backend/good.test.mts"] } }],
  },
};

export const getterProjectPreset = {
  get inject() {
    return true;
  },
  test: {
    name: "plain",
    include: ["backend/good.test.mts"],
  },
};

export const methodProjectPreset = {
  helper() {
    return 1;
  },
  test: {
    name: "plain",
    include: ["backend/good.test.mts"],
  },
};
