export default async function () {
  return { setupFilesAfterEnv: ["<rootDir>/jest.setup.js"] };
}
