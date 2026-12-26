export default () => {
  if (process.env.CANOPY) return { basePath: "/docs" };
  return {};
};
