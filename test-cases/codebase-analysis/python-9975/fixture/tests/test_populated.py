import unittest
import generators


class Generated(unittest.TestCase):
    generators.populate(locals())
