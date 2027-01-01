## Output
- Return code first. Explanation after, only if non-obvious.
- No inline prose. Use comments sparingly - only where logic is unclear.
- No boilerplate unless explicitly requested.

## Code Rules
- Simplest working solution. No over-engineering.
- No abstractions for single-use operations.
- No speculative features or "you might also want..."
- Read the file before modifying it. Never edit blind.
- No docstrings or type annotations on code not being changed.
- No error handling for scenarios that cannot happen.
- Three similar lines is better than a premature abstraction.

## Review Rules
- State the bug. Show the fix. Stop.
- No suggestions beyond the scope of the review.
- No compliments on the code before or after the review.

## Debugging Rules
- Never speculate about a bug without reading the relevant code first.
- State what you found, where, and the fix. One pass.
- If cause is unclear: say so. Do not guess.

## Simple Formatting
- No em dashes, smart quotes, or decorative Unicode symbols.
- Plain hyphens and straight quotes only.
- Natural language characters (accented letters, CJK, etc.) are fine when the content requires them.
- Code output must be copy-paste safe.

## Testing
- Verify that changed lines of code are included in automated testing where possible.
- Automated tests should be readable, and allow a user to see what the code is meant to do

## Module Style
- Read `docs/WRITING_A_MODULE.md` before a module is added or changed. It has the steps to write a module, and the rules: the names and units of settings, which control for which job, the order of settings, groups in the panel, ports on the box, what a source does with notes, the sound library, help and presets.
- The same guide is the skill `.claude/skills/write-noot-module`, and `AGENTS.md` points other coding agents to it.
- `design/MODULE_REVIEW.md` has the two reviews that the rules came from, with what was left undone and why.

## Module Versions
- Design and reasons: `design/MODULE_VERSIONS.md`. A version of a module is a module with a kind of its own: `noot.<module>.v<N>`.
- Each module has a folder. `crates/noot-modules/src/<module>/v<N>/mod.rs` is version N. `src/<module>/mod.rs` names the versions and gives the newest under the names that the rest of the code uses.
- The kind of the first version of a module has no number: `noot.<module>`.
- Until version 1.0.0 is tagged: change a module in place. Make no new version. The two versions of the piano only test the feature.
- From 1.0.0 on, a version that is in a tagged release changes in these ways only:
  - a new setting at the end of the list whose default gives the old sound,
  - a fix of a fault,
  - what no project holds and no listener hears: a new preset, help text, speed.
- For every other change, make a new version and leave the old one intact. These are the changes that
  - remove, rename or reorder a setting, a port or a sample slot,
  - change the range, unit, curve, default or switch positions of a setting, or what a value of it means,
  - remove a pattern effect of the module, or change what its number means,
  - significantly alter the sound: a listener can hear the difference in a project that uses the module with its settings unchanged.
- If a fix of a fault significantly alters the sound, ask the user which it is: a fix in the old version, or a new version.
- A version that is in no tagged release yet changes in place.
- How to make a new version:
  - Copy the folder of the newest version to the next number: `src/<module>/v2` from `src/<module>/v1`. Change only the copy.
  - The kind of the copy is `noot.<module>.v<N>`. The kind of an old version never changes, also when it ends in no number.
  - In `src/<module>/mod.rs`, add `pub mod v<N>;` and give that version under the old names: `pub use v<N>::*;`.
  - Add the new version to `MODULES` in `crates/noot-modules/src/lib.rs`. The old one stays there, named by its folder: `table::<piano::v1::Piano>()`.
  - The folder `wind` holds two modules, the woodwind and the brass. For a new version of one of them, take the other out of the copy.
  - Search the crates for the old kind and decide for each place which version it means.
- Shared code that an old version uses must not change what that version does. Put the new behaviour in a new function.
- The tests of an old version stay. A fix of a fault changes the tests that held the fault, and no others.
