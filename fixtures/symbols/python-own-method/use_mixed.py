from mixed import View, Child


def read(view: View, child: Child):
    view.own()
    view.inherited()
    child.local()
    child.own()
    child.inherited()


def build():
    view = View()
    child = Child()
    view.own()
    view.inherited()
    child.local()
    child.own()
    child.inherited()
