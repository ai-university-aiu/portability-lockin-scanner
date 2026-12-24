# Import the path tools - Purpose: Find the built program and examples
import pathlib
# Import the module path - Purpose: Load the wrapper from the source tree
import sys
# Import the test framework - Purpose: Standard library only
import unittest

# Find the repository folder - Purpose: Two levels above this file
ROOT = pathlib.Path(__file__).resolve().parents[3]
# Make the wrapper importable - Purpose: No installation needed
sys.path.insert(0, str(ROOT / "libraries" / "python"))
# Import the wrapper - Purpose: The code under test
import portability_lockin_scanner as wrapper

# Name the built program - Purpose: Build with cargo first
PROGRAM = str(ROOT / "target" / "debug" / "portability_lockin_scanner")
# Name the inputs - Purpose: The shipped examples
INPUTS = ROOT / "conformance" / "inputs"


# Define the tests - Purpose: The wrapper must return the program's own answers
class WrapperTest(unittest.TestCase):
    # Define the finding test - Purpose: Exit one with a report
    def test_scan_returns_report_and_code(self):
        # Scan the example - Purpose: Through the wrapper
        report, code = wrapper.portability_lockin_scanner_scan(INPUTS / "example_project", INPUTS / "rules.json", program=PROGRAM)
        # Check the answer - Purpose: Same verdict as the program
        self.assertEqual((code, report["verdict"]), (1, "fail"))

    # Define the target test - Purpose: Options are passed through
    def test_target_and_comments_are_passed(self):
        # Scan with both options - Purpose: Staying on Google
        report, code = wrapper.portability_lockin_scanner_scan(INPUTS / "example_project", INPUTS / "rules.json", target_platform="google_cloud", include_comments=True, program=PROGRAM)
        # Check the answer - Purpose: No exit cost
        self.assertEqual((code, report["target_platform"]), (0, "google_cloud"))

    # Define the error test - Purpose: Errors raise with the code
    def test_error_raises(self):
        # Expect the error - Purpose: A missing folder
        with self.assertRaises(wrapper.PortabilityLockinScannerError) as caught:
            # Scan nothing - Purpose: Unreadable input
            wrapper.portability_lockin_scanner_scan("/no/such/folder", INPUTS / "rules.json", program=PROGRAM)
        # Check the code - Purpose: Three
        self.assertEqual(caught.exception.exit_code, 3)


# Run when executed - Purpose: Plain python can run this file
if __name__ == "__main__":
    # Start the tests - Purpose: Standard runner
    unittest.main()
