const omit = () => ["**/draft/**"]
export default { test: { exclude: ["**/skip/**", ...omit()] } }
