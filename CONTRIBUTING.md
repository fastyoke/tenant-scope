# Contributing to tenant-scope

Bug reports, fixes and documentation are welcome. For a new feature or a change
to the public API, open an issue first so we can agree on it before you write
the code.

## Run the checks

CI runs these on every pull request:

```sh
cargo fmt --check
cargo clippy --no-default-features --features "sqlite escape-hatch" --all-targets -- -D warnings
cargo test --no-default-features --features "sqlite escape-hatch"
cargo test --no-default-features --features sqlite
```

A bug fix needs a test that fails without it.

## Sign your commits

Every commit needs a sign-off. It says that you wrote the change, or otherwise
have the right to submit it, as set out in the
[Developer Certificate of Origin](DCO):

```sh
git commit -s
```

That adds a `Signed-off-by` line with your name and email. To add it to commits
you already made:

```sh
git rebase --signoff origin/master
```

If you used an AI tool, the sign-off is still yours: you are the one who
certifies the change.

There is no other agreement to sign. Your contribution is licensed under the
same terms as the project, stated in the License section of the
[README](README.md), without any additional terms or conditions.

## Report a security problem

Not in a public issue: see [SECURITY.md](SECURITY.md).
