# Key info sources

- MCP servers that should be connected:
  - https://learn.microsoft.com/api/mcp
  - https://docs.xbox.com/mcp
- Links:
  - https://github.com/Microsoft/DirectX-Specs
  - https://github.com/microsoft/DirectX-Graphics-Samples
  - https://github.com/microsoft/DirectXMath
- If you use rtings.com, then ensure that it is a logged-in session because I have an rtings
  rtings membership and you need to be logged in to fully access the site.
  - If it's not logged in, pause and ask the user the login.

# Markdown

- Tables:
  - Markdown tables must be padded and aligned in a way to make them easy to read in a plaintext editor, not only in a Markdown viewer.
  - Never wrap a table row with long contents into another table row, because this results in a separate table row which makes the table harder to read.
- Mathematical notation:
  - Any mathematical notation in Markdown files (LaTeX, KaTeX, MathJax, etc) must display properly in VSCode's Markdown previewer and GitHub.com's Markdown displayer.

# Repo layout

- `Program` holds runnable stuff.
- `Library` contains shared stuff that isn't runnable.
- `Test` contains all test stuff.
- Every Rust package is a member of the Cargo workspace in the root `Cargo.toml`.

# Display config

To correctly do frame pacing and input latency minimization, the repo assumes:

- You are using a G-SYNC compatible monitor
- You are using an Nvidia GPU
- You have set these global settings in the Nvidia App or the Nvidia Control Panel:
  - Low Latency Mode = On
  - Max Frame Rate = floor(R - ((R*R) / 3600)), where R = monitor refresh rate
    - For 015JSG, a 240 Hz monitor, MFR = 224
  - Monitor Technology = G-SYNC Compatible
  - Vertical Sync = On

Frame pacing and input latency minimization can be done with other hardware and setups, but I
don't have the resources to do that development and validation.

# Display restriction

Only use display 015JSG.

The repo supports only 015JSG's setup: 3840 x 2160 at 150% Windows display scaling.

# Power and locking

- Assume that Windows' "Turn my screen off after", "Make my device sleep after" and "Make my device hibernate after" are all set to "Never", both plugged in and on battery.
- The machine may be locked or unlocked and may lock or unlock while the agent works.
- Don't lock or unlock the machine, wake or turn off its displays, or change its power settings.

# Other rules

- `.\agents\development_rules.md`
- `.\agents\workflow_rules.md`

# Where to find certain things on this machine

- Various programs: `%UserProfile%\Program\`
- Various external repositories: `%UserProfile%\RepositoryExternal\`

# Ignore human notes

You must ignore `human_notes.md`.

# Git

- Never modify any Git remotes.
- When merging into main, always use `--no-ff`.
- Commits:
  - Avoid difficult-to-review "mega-commits".
  - When it makes sense, split work into multiple commits to make it easier to review.
  - Optimize commits for human review and understanding.
  - After you make changes, commit them. There's no need to ask the user for permission to commit.
- Branches and worktrees:
  - Run `git lfs checkout` after creating a new worktree.
  - I often use the feature in agent desktop apps in which each new session uses a new branch and worktree.
    - However, a problem I've observed is that sometimes agents reuse old branches or worktree.
    - Another problem is that sometimes agents create a worktree but not a new branch and instead use Git's weird "detached" thing.
    - So, when creating a new worktree for a new session, you must:
      - Never reuse an old branch+worktree.
      - Always create a proper branch.
      - Create a name that is human readable and uses a UUID, and use that exact name for both the worktree folder and the branch.

# More development rules

## Style

- For single and double quotes, only use the ASCII forms: `'`, `"`
- Never use these: `“`, `”`, `‘`, `’`, etc.

## PowerShell

All PowerShell scripts must:

- Run on Powershell 7 or higher.
- Use `Set-StrictMode -Version Latest`.
- Use `$ErrorActionPreference = 'Stop'`.

## Application compatibility

Do not attempt to maintain any sort of application compatibility between different commits of the repo because this creates unwanted complexity.

## Platform compatibility

- Support Windows 11 x64 as the only development platform.
- Support Windows 11 x64 as the only target platform.
