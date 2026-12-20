#!/usr/bin/env bash
# Retired entry point. A partial Linux run cannot verify the Windows API.
printf '%s\n' 'Run pwsh -NoProfile -File scripts/check-project.ps1 on Windows.' >&2
exit 2
