from missing_package import External


class Parent:
    def inherited(self):
        return 1


class View(Parent, External):
    def own(self):
        return 2

    def read(self):
        self.own()
        self.inherited()


class Child(View):
    def local(self):
        return 3

    def read_child(self):
        self.local()
        self.own()
        self.inherited()
