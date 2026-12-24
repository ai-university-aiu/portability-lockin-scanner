# Import the JSON reader - Purpose: The program answers in JSON
import json
# Import the operating system module - Purpose: Read the program path setting
import os
# Import the process runner - Purpose: This wrapper only runs the program
import subprocess


# Define the error class - Purpose: Carry the exit code and the error response
class PortabilityLockinScannerError(Exception):
    # Define the constructor - Purpose: Keep both values
    def __init__(self, exit_code, response):
        # Set the message - Purpose: Readable traceback
        super().__init__(f"portability_lockin_scanner exit code {exit_code}: {response}")
        # Keep the code - Purpose: Callers branch on it
        self.exit_code = exit_code
        # Keep the response - Purpose: Callers read the details
        self.response = response


# Define a function called portability_lockin_scanner_scan - Purpose: Scan a project and return the report and exit code
def portability_lockin_scanner_scan(path, rules, target_platform=None, include_comments=False, program=None):
    # Choose the program - Purpose: The argument, then the setting, then the search path
    program = program or os.environ.get("PORTABILITY_LOCKIN_SCANNER_PROGRAM", "portability_lockin_scanner")
    # Build the arguments as one value each - Purpose: No shell, and a leading dash cannot become an option
    arguments = [program, "scan", f"--path={path}", f"--rules={rules}", "--output_format=json"]
    # Add the target when given - Purpose: Optional
    if target_platform is not None:
        # Append it - Purpose: As one value
        arguments.append(f"--target_platform={target_platform}")
    # Add the comment switch when asked - Purpose: Optional
    if include_comments:
        # Append it - Purpose: A plain switch
        arguments.append("--include_comments")
    # Run the program - Purpose: All decisions are made there
    result = subprocess.run(arguments, capture_output=True, text=True, encoding="utf-8", check=False)
    # Return a report when one was printed - Purpose: Codes zero, one and three can carry one
    if result.returncode in (0, 1, 3) and result.stdout:
        # Parse and return - Purpose: The report as a dictionary and the code
        return json.loads(result.stdout), result.returncode
    # Raise otherwise - Purpose: Errors are never silent
    raise PortabilityLockinScannerError(result.returncode, result.stderr.strip())
