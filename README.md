# Relgen

`relgen` is an opinionated command-line interface (CLI) tool that simplifies creating release Pull Requests across
several repositories: one branch pair, one command, a Pull Request per repository.

## Usage

Relgen reads a GitHub token from `GITHUB_TOKEN`. It needs read access to repository contents and read/write access to
pull requests.

```bash
export GITHUB_TOKEN=<your-token>
relgen --owner my-org --repo api --repo web --head main --base prod-branch --base-name Production --reviewer alice
```

`--repo` and `--reviewer` can be used multiple times to create Pull Requests in multiple repositories and assign reviews
to multiple persons. GitHub doesn't allow requesting a review from the Pull Request's author.

Relgen will not create a Pull Request if `head` branch is not ahead of `base` branch.

Use `--dry-run` to see which repositories would get a Pull Request without creating any.

To get a comprehensive list of all available commands and options, you can use the `--help` flag:

```bash
relgen --help
```

`relgen --version` prints the installed version.

## Configuration

Repositories and reviewers are stored per owner in a TOML file, so a release run only needs the branches and the owner:

```toml
[owners.acme]
repos = ["api", "web"]
reviewers = ["alice", "bob"]

[owners.other-org]
repos = ["service"]
reviewers = ["carol"]
```

`relgen --owner acme ...` then creates Pull Requests for `api` and `web` and requests reviews from `alice` and `bob`,
while `--owner other-org` uses only its own lists. Owner names are matched case-insensitively, and an owner without a
section needs `--repo` on the command line.

Relgen reads `~/.relgen.toml` from your home directory (`%USERPROFILE%\.relgen.toml` on Windows), unless the
`--config` flag points somewhere else.

`--repo` and `--reviewer` override the matching list of the selected owner. The lists are resolved independently, so
`--repo api` together with a section that only sets `reviewers` works as expected. Duplicate entries are removed, and
the singular keys `repo` / `reviewer` are accepted as well.

A missing default config file is ignored, and `relgen config set` creates the file when it does not exist yet. For a
release run, a `--config` path that does not exist is an error, and any file that fails to parse is an error; unknown
keys are rejected so typos don't pass silently.

### Choosing repositories and reviewers interactively

```bash
relgen config set --owner acme
```

lists the repositories of `acme`, opens a fuzzy multi-select with the currently configured repositories already selected,
and then asks about reviewers. Type to filter, space toggles an entry, the right arrow selects the entries that match
the current filter (use it on an unfiltered list to select everything — it replaces the selection rather than adding to
it) and the left arrow clears the selection. The reviewer prompt uses the organization's members, which requires a token
with `read:org`; if the members cannot be listed (personal account, or the token is not allowed to see them) relgen
falls back to typing usernames by hand.

The picked lists replace that owner's section, other owners are left untouched, and the file is written to
`~/.relgen.toml` unless `--config <path>` says otherwise; a missing file is created. Cancelling the prompts (Esc or
Ctrl+C) leaves the file unchanged, and the command refuses to start without a terminal.

With a config file in place, the example above becomes:

```bash
relgen --owner acme --head main --base prod-branch --base-name Production
```

### Showing the config

```bash
relgen config show
```

prints the config file as it is on disk, comments included, after checking that relgen can parse it. `--config
<path>` prints another file; a missing file, a file that does not parse, and unknown keys are errors.

## Installation

[Archives of precompiled binaries for relgen are available for Windows, macOS and Linux.](https://github.com/Luladjiev/relgen/releases)

### Using Cargo

Installing `relgen` through Cargo is the easiest way to get started. You can install it by running the following
command:

```bash
cargo install relgen
```

### Building from source

You can also build `relgen` from source by running the following command:

```bash
cargo install --path .
```

## Development

`relgen` is developed using the [Rust programming language](https://www.rust-lang.org/) and
the [Cargo package manager](https://doc.rust-lang.org/cargo/).

You can clone the repository
and run the project locally using the following commands:

```bash
git clone https://github.com/luladjiev/relgen.git
cd relgen
cargo run
```

## Contributing

We welcome contributions from the community! Feel free to submit a Pull Request or open an issue if you find any bugs or
have suggestions for improvements.

## License

`relgen` is licensed under the [MIT License](https://choosealicense.com/licenses/mit/), a permissive license that lets
you do anything with the code with proper attribution and without warranty.
