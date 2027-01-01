FLAG = True


if FLAG:
    class Choice:
        def choice_total(self):
            return 1
else:
    class Choice:
        def other_choice(self):
            return 2


def use():
    return Choice().choice_total()


if __name__ == "__main__":
    print("duplicate class choice:", use())
