import { metadataOptions, buildExports } from "./metadata-options";

module.exports = require("./metadata-options");
module.exports = buildExports();
module.exports = { ...metadataOptions, metadata: { title: "Card" } };
module.exports = ({ title: "Card" } as const);
module.exports = "Card";
// no-mistakes-disable-next-line nextjs-metadata-exports-location -- checked statically in the build
module.exports = buildExports();
module.exports = `Card`;
module.exports = `Card ${metadataOptions}`;
