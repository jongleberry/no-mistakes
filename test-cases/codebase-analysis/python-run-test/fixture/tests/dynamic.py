from app.method import runTest

exec("import unittest; Smoke = type('Smoke', (unittest.TestCase,), {'runTest': runTest})")
