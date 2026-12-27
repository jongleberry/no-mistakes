const create = function () { return ({ production: { basePath: "/docs" }, preview: {} }); };
const configs = create;
export default configs().production;
