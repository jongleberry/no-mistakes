export default () => {
  const { preview: chosen } = { production: { basePath: "/docs" }, preview: {} };
  return chosen;
};
