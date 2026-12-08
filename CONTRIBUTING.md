# Contributing to rushdown-tilde

Thank you for your interest in contributing. Bug reports, fixes and new tests are
all welcome.

## Getting started

```bash
git clone https://github.com/your-username/rushdown-tilde
cd rushdown-tilde
cargo test
```

The minimum supported Rust version is 1.87, the same as rushdown.

## Making changes

1. Fork the repository and create a branch from `main`.
2. Write a failing test for the behaviour you want, then make it pass.
3. Keep the crate's rules in step with
   [pymdownx.tilde](https://facelessuser.github.io/pymdown-extensions/extensions/tilde/)
   unless the change says why it differs.
4. Update the README and the doc comments when behaviour or options change.
5. Open a pull request using the template.

## Quality checks

Run these before opening a pull request; CI runs the same ones.

```bash
cargo fmt --all -- --check
cargo clippy --all-targets -- -D warnings
cargo test
cargo doc --no-deps
cargo audit
cargo deny check
```

## Commit messages

Commits follow [Conventional Commits](https://www.conventionalcommits.org/).
release-plz reads them to choose the next version and write the CHANGELOG, so the
type matters:

| Type | Effect |
| --- | --- |
| `feat` | minor version bump |
| `fix`, `perf` | patch version bump |
| `feat!` or a `BREAKING CHANGE:` footer | major version bump |
| `docs`, `test`, `refactor`, `ci`, `chore`, `build`, `style` | no release on their own |

Examples:

```text
feat: add an option to disable strike
fix: keep a tilde run of four literal
docs: describe no_space in the README
```

Keep the subject under 72 characters, in the imperative mood, without a final
period.

## Release process

Releases are automated with [release-plz](https://release-plz.dev/):

1. Every push to `main` opens or updates a release pull request with the version
   bump and CHANGELOG entries.
2. Merging that pull request creates the git tag and the GitHub release
   (`release.yml`). Versions are read from git tags.
3. Publishing that GitHub release triggers `publish.yml`, which publishes the
   crate to crates.io. It can also be run by hand for a tag.

## Questions

Open a discussion or an issue on GitHub.

## License

By contributing, you agree that your contributions are licensed under the MIT
license, as the project is.
