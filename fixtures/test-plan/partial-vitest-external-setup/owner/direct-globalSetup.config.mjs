const name = process.env.SETUP_NAME || "setup";
export default { test: { include: ["owner.test.ts"], globalSetup: ["../shared/" + name + ".ts"] } };
