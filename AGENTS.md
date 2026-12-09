# Working on Keyloom

Keyloom is a Rust desktop application whose interface is drawn with GPUI
and GPUI Kit. Follow the existing code patterns and keep changes focused
on the requested work.

Before writing, reviewing, or refactoring Rust code, invoke the `rust-skills`
skill and follow its guidance.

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
- **Its own look, on every desktop.** Keyloom has a design of its own,
  described in [docs/Design_System.md](docs/Design_System.md): follow its
  colors, type, shapes, and components, keep the accent for what is
  changed or live, and follow the desktop's light or dark preference
  with Keyloom's own light and dark palettes. Changes and features must
  work across all major desktop environments. Prefer shared desktop
  standards, detect optional integration capabilities, and provide usable
  fallbacks when a desktop does not support them. Do not make core
  workflows depend on a service only one desktop provides. Consider
  compatibility beyond the development desktop when implementing and
  validating changes, and state any compatibility that could not be
  verified.
- **Make the interface beautiful and delightful.** Treat visual polish,
  consistency, responsiveness, accessibility, and thoughtful feedback as part
  of feature quality. Follow the patterns the design system establishes and
  use purposeful details that help users understand and enjoy the
  application.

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
  User-facing copy never mentions GPUI, Rust, or anything else about how
  Keyloom is built: the people Keyloom is for don't need to know which
  toolkit it was built with.
- `docs/Design_System.md`: how the interface looks: colors, type,
  shapes, components, and layout. `src/shell/theme.rs` and the widgets
  follow it. When a change adds a color, a component, or a pattern, or
  changes one, update it in the same change; the theme and this document
  must agree.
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
cargo check --no-default-features --locked
cargo clippy --all-targets --locked -- -D warnings
cargo test --locked
```

Keyloom's interface is drawn with GPUI and GPUI Kit (`src/shell/`), and
is a feature of the build, `gpui`, which is on by default.

The `--no-default-features` check builds Keyloom without it. The
application's state and logic must not name the toolkit: only
`src/shell/` may use GPUI. If the check fails, move the toolkit use
behind the feature (an `Effect` for the shell to perform, or a `Host`
function), not the other way round.

Keyloom builds with Rust 1.100 or newer (`rust-version` in Cargo.toml);
`rustup update stable` when the local toolchain is older. Building links
the desktop's xcb and xkbcommon libraries: where their development
packages are missing, `build.rs` points the linker at the versioned
libraries every desktop has, so nothing needs installing. Fontconfig,
Wayland, and Vulkan are opened when the application runs.

`cargo test --locked` runs every test, the application's logic and the
interface alike. The interface's tests (`#[gpui_kit::test]`) open the
window on GPUI's test platform, which draws to no screen and needs no
display: they run anywhere `cargo test` does. They drive the window
through `src/shell/testing.rs`, by the text the controls show, and read
back what is drawn; nothing is asserted about pixels. A control a test
must find or press is recorded with `.test_support()` or
`.test_text(..)`; use the widgets in `src/shell/widgets.rs`, which
record themselves.

While working on the logic alone,
`cargo test --no-default-features --locked` runs its tests without the
interface. It does not replace the commands above.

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
