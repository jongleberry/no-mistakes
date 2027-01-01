class WalrusDefault:
    def default_total(self):
        return 1

    def helper(self, value=(default_total := lambda self: 2)):
        return value

    def use(self):
        return self.default_total()


if __name__ == "__main__":
    print("class default walrus:", WalrusDefault().use())
