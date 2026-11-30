# Working on Keyloom

Keyloom is a Rust desktop application built with libcosmic. Follow the
existing code patterns and keep changes focused on the requested work.

Before writing, reviewing, or refactoring Rust code, invoke the `rust-skills`
skill (when available) and follow its guidance.

## Guiding principles

[docs/Guiding_Principles.md](docs/Guiding_Principles.md) is the full
statement of these principles and of how Keyloom describes itself. In
short:

- **Simplicity.** Users should be able to do everything through an
  easy-to-use interface. Make common tasks obvious and easy, with sensible
  defaults and clear language. Use progressive disclosure: reveal advanced
  options when users seek them out or the task requires them, keeping
  everyday workflows approachable while preserving depth and control for
  users who want it. Avoid adding controls, settings, or steps without a
  clear user need.
- **Feel at home on COSMIC and work across desktops.** Use libcosmic's
  conventions and integration capabilities to provide a first-party-quality
  experience on COSMIC. Changes and features must also work across all major
  desktop environments. Prefer shared desktop standards, detect optional
  integration capabilities, and provide usable fallbacks when a desktop does
  not support them. Do not make core workflows depend on COSMIC-only services.
  Consider compatibility beyond the development desktop when implementing and
  validating changes, and state any compatibility that could not be verified.
- **Make the interface beautiful and delightful.** Treat visual polish,
  consistency, responsiveness, accessibility, and thoughtful feedback as part
  of feature quality. Follow established libcosmic patterns and use purposeful
  details that help users understand and enjoy the application.

## Keep product documentation current

Treat the product docs as a durable description of Keyloom, not a changelog
for every implementation detail. Update them when a change adds, removes, or
materially changes a real user-facing capability, workflow, supported setup,
data or persistence behavior, backend integration, important limitation, or
roadmap commitment.

- `docs/Guiding_Principles.md`: the principles and the messaging (tagline,
  description). The README, `site/index.html`, and the app's own
  descriptions (About dialog, setup welcome page) use its wording; when the
  messaging changes, change this document first and keep them in step.
  User-facing copy never mentions COSMIC, libcosmic, or anything else
  about how Keyloom is built: the people Keyloom is for don't need to
  know which desktop it was built for.
- `docs/Current_Features.md`: describe implemented capabilities and relevant
  limitations at the product level. Keep it accurate, but do not catalog every
  control behavior or presentation detail.
- `docs/Upcoming_Features.md`: track capabilities a user would notice that are
  planned but not built. Remove an entry when the capability ships and
  `Current_Features.md` describes it. Do not add entries for routine polish.
- `docs/Technical_Backlog.md`: track engineering work with no user-facing
  feature of its own, such as test infrastructure, packaging, and
  investigations. Keep user-visible limitations in `Current_Features.md` and
  record only what an approach would have to solve.
- `docs/Supported_Keyboards.md`: list every keyboard Keyloom recognises by
  its identifiers (`KNOWN_KEYBOARDS` in `src/known.rs`) and draws specially,
  with how each entry was verified. Whenever a recognised model, family,
  deck, or the way keyboards are identified is added or changed, update this
  list and the "Recognised keyboards" section of
  `docs/Form_Factor_Detection.md` in the same change; the table and the
  code must agree.

Documentation updates are generally unnecessary for animations, spacing,
styling, copy edits, small usability refinements, internal refactors,
test-only changes, or bug fixes that merely restore already documented
behavior. Update the docs only when one of those changes materially alters a
documented workflow or limitation.

When a documentation update is warranted, update the affected document(s)
alongside the implementation and keep them consistent. Do not edit both files
mechanically when only one is relevant. If no product documentation is needed,
no documentation-only change or routine justification in the final response
is required.

## Format and validate

Add or update meaningful tests when behavior changes. Before completing a
Rust code change, and before any commit, run these commands from the
repository root in order:

```sh
cargo fmt --all
cargo fmt --all -- --check
cargo clippy --all-targets --locked -- -D warnings
cargo check --no-default-features --locked
cargo test --verbose --locked
```

Keyloom's interface is a feature of the build, and it is moving from
libcosmic (`cosmic`, the default, which is what ships) to GTK 4 and
libadwaita (`gtk`, in `src/adwaita/`, built screen by screen, following
the GNOME Human Interface Guidelines).

The `--no-default-features` check builds Keyloom with neither. The
application's state and logic must not name a toolkit: only
`src/app/shell.rs`, `src/ui/`, `src/cosmic_store.rs`, and
`src/icons.rs` may use libcosmic, and only `src/adwaita/` may use GTK.
If the check fails, move the toolkit use behind its feature (an
`Effect` for the shell to perform, or a `Host` function), not the
other way round.

When a change touches `src/adwaita/`, or anything it draws from, also
run the GTK interface's checks. They need the GTK and libadwaita
headers and a compositor that draws to no screen, which
`scripts/gtk/in-container.sh` provides in a podman container, so
nothing has to be installed on the machine:

```sh
scripts/gtk/in-container.sh cargo clippy --no-default-features --features gtk --all-targets --locked -- -D warnings
scripts/gtk/in-container.sh scripts/gtk/test.sh
GTK_BASE=docker.io/library/ubuntu:24.04 scripts/gtk/in-container.sh scripts/gtk/test.sh
```

The last runs them on the oldest GTK Keyloom is packaged for (4.14,
with libadwaita 1.5); CI runs that one. The tests write pictures of the
window to `target/gtk/<distribution>/gtk-shots/` for a person to look
at: a stylesheet a GTK does not understand fails no test. Never run
the GTK tests outside `scripts/gtk/test.sh`: they refuse to, so that
they cannot open a window on the developer's desktop.

Fix failures before committing. Do not bypass checks, weaken tests, or
suppress warnings merely to obtain a passing result. If validation is
blocked by the environment, report the exact blocker and do not claim the
checks passed or proceed with a commit.

Review formatter changes before staging. After further code edits, repeat
the affected checks so the final code is covered by validation. Keep these
commands aligned with CI when the validation workflow changes.

When a change touches what `src/xremap.rs` generates for layers, or
`scripts/xremap-harness/tests_keyloom.rs`, also run
`./scripts/verify-layers-with-xremap.sh`, which CI runs too. It builds the
pinned xremap *source* under `target/xremap-harness/` and runs the generated
documents through xremap's in-process tests. It is safe on a machine that
uses xremap: it never runs an xremap binary, opens an input device, or reads
the installed xremap or its configuration. It needs network access for the
first clone and a few minutes to build. Never verify remapping by creating a
virtual keyboard or starting another xremap: a running remapper can grab
such devices and type into the developer's session.

For documentation-only work that is not being committed, review the
documentation diff and run `git diff --check`; Rust checks are not needed.

## Finish and commit

- Review the final diff for unrelated changes and accidental files.
- Run `git diff --check` before committing.
- Preserve existing user changes; stage only files relevant to the task.
- Commit only when the user requests it.
- In the final response, summarize the change, documentation updates (or
  why none were needed), and validation results, including any checks that
  could not run.

## Releases

Releases follow [docs/Release_Process.md](docs/Release_Process.md): work
lands on `main` through pull requests, then a release pull request bumps
the version in `Cargo.toml` and carries the release notes, and
publishing a GitHub release from the merged commit tags it and starts
packaging. When asked to prepare a release, follow that document through
the release pull request. Publishing the release and pushing tags are
the maintainer's steps unless they ask for them.
