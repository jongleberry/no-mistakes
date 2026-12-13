if (new.target) throw new Error("unexpected");
test("new target b", () => verifyNewTarget());
