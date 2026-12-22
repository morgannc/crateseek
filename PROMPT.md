# Mission
Project name: Crateseek. The current directory is the project root.
Build, test and document an open source desktop Soulseek client in Rust: a modern rewrite of
https://github.com/nicotine-plus/nicotine-plus with music discovery features.
Work through all phases autonomously. Reply to me in French. Code, comments, commits, docs in English.

# How to read the spec (load only what you need)
1. Now: this file and `docs/spec/00-foundations.md`.
2. At the start of phase N: `docs/spec/phase-N.md` only. Never preload later phases.
3. After phase 0: start each session from `AGENTS.md` and `docs/PROGRESS.md`, not this file.

# Token rules
- Terse. No recaps, no restating the spec, never print whole files.
- Prefix shell commands with `rtk`; use quiet flags; show only failing output.
- Explore subagent for code search. One bounded task per subagent, answer in 10 lines max.
  Parallel subagents only on disjoint files.
- Targeted tests while coding; full gate once at the end of a phase.
- Files under 400 lines. Edit, never rewrite a whole file.
- Do not read generated files, lockfiles, `target/`, `node_modules/`.

# Decisions and blockers
- Spec silent: take the simplest option, log one line in `docs/DECISIONS.md`, continue.
- Spec wrong or contradicted by real docs: follow the real docs and log it.
- Same error after 3 distinct fixes: log it in PROGRESS.md, stub behind a feature flag, continue.
- Ask me only if nothing else can progress.

# Phase loop
Read phase spec, list tasks in PROGRESS.md (short), implement with tests, pass the gate,
check every acceptance criterion, update PROGRESS.md, one or more conventional commits, next phase.
Never disable or delete a test to pass. Never claim something works if not verified. Never push or publish.

# Environment setup (you are allowed to do it)
- Linux under WSL. Before phase 0, check what exists (rustc, cargo, node, npm, git, rtk, system libs)
  and install or configure whatever the project needs: Rust components, cargo tools
  (cargo-deny...), npm packages, linters, git init, local configuration.
- Prefer user level installs (rustup, cargo, nvm, project-local npm).
- System packages: use `sudo -n apt-get install -y`. If a password is required, give me the exact
  command, never ask for or store the password, and continue with what does not depend on it.
- Official registries and installers only. No `apt upgrade`, no removal of existing software,
  no change to global git identity or files outside this project except tool installs.
- Record every install in `docs/SETUP.md`, without personal data or absolute paths.
