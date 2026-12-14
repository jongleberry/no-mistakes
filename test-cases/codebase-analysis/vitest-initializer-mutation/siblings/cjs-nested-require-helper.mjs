export function makeProjects() {
  return [{ test: { name: "unit", include: ["unit/**/*.test.ts"] } }];
}

export const browser = {
  makeProjects() {
    return [{ test: { name: "browser", include: ["browser/**/*.test.ts"] } }];
  },
};
