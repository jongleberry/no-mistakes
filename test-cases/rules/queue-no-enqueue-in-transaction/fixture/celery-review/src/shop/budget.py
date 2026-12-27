from django.db import transaction


def fan_out():
    def leaf():
        pass

    def level0():
        leaf()
        leaf()

    def level1():
        level0()
        level0()

    def level2():
        level1()
        level1()

    def level3():
        level2()
        level2()

    def level4():
        level3()
        level3()

    def level5():
        level4()
        level4()

    def level6():
        level5()
        level5()

    def level7():
        level6()
        level6()

    def level8():
        level7()
        level7()

    def level9():
        level8()
        level8()

    def level10():
        level9()
        level9()

    def level11():
        level10()
        level10()

    with transaction.atomic():
        level11()
