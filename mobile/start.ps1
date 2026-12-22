# Keep this console running. The bridge restores the paired USB link on reconnect.
$ErrorActionPreference = "Stop"
python -B "$PSScriptRoot/bridge.py"
