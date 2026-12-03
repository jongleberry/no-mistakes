Object.assign(new Error("failed"), { code: "INVALID" });
Object["assign"](TypeError("failed"), { code: "INVALID" });
const failure = new errors.ValidationError("failed");
Object.assign(failure, { code: "INVALID" });
