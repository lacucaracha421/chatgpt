# Windows gallery builds

Follow the repository [AGENTS.md](../../../../../AGENTS.md). Finish each new
numbered `target/matchN` release with [complete-match.ps1](complete-match.ps1)
as described in the [gallery guide](README.md#numbered-windows-releases).
This keeps launch options and automatically retires older builds after a
successful check. Reuse a passing check from the same binary when available.
