# Contributing to patch‑ts

Thank you for your interest in contributing to **patch‑ts**! We’re excited to have you join the community. This document outlines the guidelines, workflows, and best practices to make contributing as smooth as possible.

## Table of Contents

- [Code of Conduct](#code-of-conduct)
- [Getting Started](#getting-started)
- [Development Setup](#development-setup)
- [Project Structure](#project-structure)
- [Workflow](#workflow)
- [Code Style](#code-style)
- [Testing](#testing)
- [Pull Requests](#pull-requests)
- [Reporting Bugs](#reporting-bugs)
- [Feature Requests](#feature-requests)
- [License](#license)

---

## Code of Conduct

We follow the [Rust Code of Conduct](https://www.rust-lang.org/policies/code-of-conduct).  
Be kind, respectful, and constructive. Harassment of any kind will not be tolerated.

---

## Getting Started

1. **Fork** the repository on [GitHub](https://github.com/elcoosp/patch-ts).
2. **Clone** your fork locally:
   ```bash
   git clone https://github.com/your-username/patch-ts.git
   cd patch-ts
   ```
3. **Install dependencies** (you need Rust and `just`):
   ```bash
   curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
   brew install just       # macOS
   # or: cargo install just
   ```
4. **Build** the project:
   ```bash
   cargo build
   ```

---

## Development Setup

We use a [`justfile`](justfile) for common tasks. Run `just` to see all available recipes:

- `just build` – Compile the project.
- `just test` – Run the full test suite.
- `just test-verbose` – Run tests with output (`--nocapture`).
- `just fmt` – Format code with `rustfmt`.
- `just lint` – Lint with `clippy` (`-D warnings`).
- `just bench` – Run benchmarks (criterion, stable toolchain).
- `just run -- <args>` – Run the binary with arguments.
- `just install` – Install the binary locally via `cargo install --path .`.

We recommend setting up a pre‑commit hook that runs `just fmt && just lint` to keep the codebase clean.

---

## Project Structure

```
.
├── src/                    # Root package: the `patch-ts` binary shim (main.rs)
│   │                       # plus the §2 G5 re-export shell (lib.rs) and the
│   │                       # dispatch composition root (cli/mod.rs — it stays
│   │                       # here because the MCP crate depends on the CLI
│   │                       # crate's argument types, §3.2)
├── crates/
│   ├── patch-ts-core/      # AST/language layer, matching, the patch
│   │                       # engine, repair/heal, recall + sessions,
│   │                       # knowledge graph, patch history, symbol index,
│   │                       # comment preservation, LLM-output sanitizer,
│   │                       # provenance records, semantic diff, call
│   │                       # graph, FileSystem abstraction, WASM plugin
│   │                       # host (slices 1 and 4), the in-memory library
│   │                       # API, predictive context engine, SCITT signing,
│   │                       # CRA attestation, fix suggester, diff
│   │                       # extractor, curiosity test generator, config
│   │                       # loader and adaptive-threshold helpers
│   │                       # (slice 5)
│   ├── patch-ts-gate/      # Gate stage registry + runners, score, review,
│   │                       # evolve, security/OWASP, compile check, LSP
│   │                       # client, post-patch verification (slices 2
│   │                       # and 4), invariant checker, spec validator and
│   │                       # pipeline runner (slice 5)
│   ├── patch-ts-cli/       # CLI argument types (cli/types.rs), every
│   │                       # command handler (slices 3-5), the interactive
│   │                       # TUI, the remote diff fetchers, the input
│   │                       # validators and the host-only lsp/watch
│   │                       # backends, plus the visual diff presentation
│   │                       # (highlight, word_diff, diff_view, render_md,
│   │                       # scorecard)
│   ├── patch-ts-mcp/       # MCP server (server.rs stdio + HTTP), tool
│   │                       # handlers, resource handlers, policy gateway,
│   │                       # mcp/mcp-http/mcp-gateway subcommand adapters,
│   │                       # dashboard + coverage support (slices 4-5)
│   ├── patch-ts-wasm/      # WASM bindings for browser usage
│   └── plugin-interface/   # WIT plugin contract + wasmtime host bindings
├── tests/                  # Integration tests (cross-crate, incl. the
│   │                       # workspace_core_tests / workspace_gate_tests /
│   │                       # workspace_cli_tests / workspace_mcp_tests /
│   │                       # workspace_cli_handlers_tests crate-boundary
│   │                       # pins)
├── benches/                # Criterion benchmarks
├── justfile                # Task runner recipes
├── Cargo.toml              # Workspace + root package manifest
└── README.md               # Project overview
```

---

## Workflow

1. Create a **branch** from `main` for your work:
   ```bash
   git checkout -b feat/my-feature
   ```
2. Make your changes, following the [Code Style](#code-style) and [Testing](#testing) guidelines.
3. **Commit** early and often with descriptive messages.
4. When ready, push your branch and open a **pull request** against `main`.

We squash‑merge PRs to keep a linear history. Please ensure your branch is up to date with `main` before opening the PR.

---

## Code Style

- We use `rustfmt` with the default settings. **Run `just fmt` before committing.**
- Clippy warnings are treated as errors. **Run `just lint` and fix any issues.**
- Prefer `anyhow::Result` for fallible functions; use `thiserror` for library errors.
- Keep functions small and focused. A function should do one thing well.
- Use `serde` derives for serializable types.
- When adding a new CLI subcommand, register its argument struct in the
  `patch-ts-cli` crate's `cli/types.rs` (workspace slice 3) and its dispatch
  arm in `src/cli/mod.rs`; once the handler's dependency surface closes over
  the core and gate crates, move the handler file into the crate's `cli/`.
  MCP tools follow the same rule in `patch-ts-mcp`: the tool schema goes in
  `handlers.rs`, the `patch-ts://` resource in `resources.rs`, and the
  policy gate in `gateway.rs` (workspace slice 4).
- Write doc comments (`///`) for public API items.
- Use `#[arg]` attributes for clap argument descriptions.

---

## Testing

All changes must pass the full test suite. We use:

- **Unit tests** – inline `#[cfg(test)]` modules in source files.
- **Integration tests** – under `tests/` using `assert_cmd` and `tempfile`.
- **Property‑based tests** – `proptest` in `tests/proptest_repair.rs`.
- **Benchmarks** – `criterion` in `benches/patch_benchmark.rs`.

### Run Tests

```bash
just test
```

If you add a new feature, **add tests that cover the happy path, error conditions, and edge cases**. For CLI commands, use `assert_cmd::Command::cargo_bin("patch-ts")` to invoke the binary.

### Coverage

Line coverage is measured with `cargo-llvm-cov`:

```bash
just coverage        # terminal summary
just coverage-lcov   # lcov.info for CI/tooling
```

CI enforces a minimum line-coverage threshold via the `COVERAGE_THRESHOLD`
environment variable in `.github/workflows/ci.yml` — raise it as coverage
grows; the goal is 100%.

---

## CI / CD

- **`.github/workflows/ci.yml`** — formatting, clippy (pedantic denied
  workspace-wide, zero allowances), tests on Linux/macOS/Windows, coverage
  gate, and release builds.
- **`.github/workflows/release.yml`** — triggered by `v*` tags: generates the
  changelog with **git-cliff** (`cliff.toml`), builds release binaries for
  Linux (x86_64 + aarch64), macOS (x86_64 + aarch64) and Windows, attaches
  them to a GitHub release, and publishes to crates.io.
- **`.github/workflows/publish.yml`** — publishes to crates.io on published
  releases.
- **`.github/dependabot.yml`** — weekly GitHub Actions and Cargo updates.

### Changelog

Commit messages follow [Conventional Commits](https://www.conventionalcommits.org/)
(`feat:`, `fix:`, `perf:`, `docs:`, `test:`, `refactor:`, `chore:`).
The changelog is generated by git-cliff; release notes come from the latest
section it produces.

---

## Pull Requests

- Provide a **clear title** and **description** of what the PR does and why.
- Reference any related issues (`Fixes #123`).
- Ensure **all tests pass** and **clippy is clean** (`just lint`).
- If your change adds a new dependency, justify it in the PR description.
- Keep PRs focused – one feature or fix per PR. Large changes can be split into smaller, reviewable chunks.
- A maintainer will review your PR. Address feedback promptly and keep the discussion constructive.

---

## Reporting Bugs

Open a [GitHub Issue](https://github.com/elcoosp/patch-ts/issues) with:

- A clear, descriptive title.
- Steps to reproduce the bug.
- Expected vs actual behaviour.
- Your OS, Rust version (`rustc --version`), and patch‑ts version (`patch-ts --version`).
- Any relevant error messages or logs.

---

## Feature Requests

We love ideas! Before opening a feature request, check existing issues to see if it’s already being discussed.  
Describe the problem you’re trying to solve and, if possible, suggest an approach.  
For larger features, consider opening a **discussion** first to get feedback from maintainers and the community.

---

## License

By contributing, you agree that your contributions will be licensed under the MIT License (the same as the project).  
See [LICENSE](LICENSE) for details.

---

*Thank you for helping make patch‑ts better!*
