test("plain", { retry: 2 }, () => {});
test.each([1, 2])("each %i", { retry: 2 }, () => {});
suite("suite", { retry: 2 }, () => {});
