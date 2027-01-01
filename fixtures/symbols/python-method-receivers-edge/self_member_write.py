class SelfWrite:
    def replace(self):
        self.selfwrite_total = lambda: 2

    def selfwrite_total(self):
        return 1

    def use(self):
        self.replace()
        return self.selfwrite_total()


if __name__ == "__main__":
    print("self member replacement:", SelfWrite().use())
