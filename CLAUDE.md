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

## Module Versions
- Design and reasons: `design/MODULE_VERSIONS.md`. A version of a module is a module with a kind of its own: `noot.<module>.v<N>`.
- Until version 1.0.0 is tagged: change a module in place. Make no new version. The two versions of the piano only test the feature.
- From 1.0.0 on, for a module that is in a tagged release: make a new version, and leave the old one intact, when a change
  - removes, renames or reorders a setting, a port or a sample slot,
  - changes the range, unit, curve, default or switch positions of a setting, or what a value of it means,
  - removes a pattern effect of the module, or changes what its number means,
  - significantly alters the sound: a listener can hear the difference in a project that uses the module with its settings unchanged. A fix of a fault that can be heard counts.
- Make no new version for: a new setting at the end of the list whose default gives the old sound, a new preset, help text, speed, a fix of a crash, or a change to a version that is in no tagged release yet.
- How to make a new version:
  - If the module is one file `crates/noot-modules/src/<module>.rs`, `git mv` it to `src/<module>/v1/mod.rs` and add `src/<module>/mod.rs` that gives the newest version under the old names.
  - Copy the folder of the newest version to the next number. Change only the copy.
  - The kind of the copy is `noot.<module>.v<N>`. The kind of an old version never changes, also when it ends in no number.
  - Add the new version to `MODULES` in `crates/noot-modules/src/lib.rs`. The old one stays there.
  - Search the crates for the old kind and decide for each place which version it means.
- An old version changes only as much as it must to still build.
- Shared code that an old version uses must not change what that version does. Put the new behaviour in a new function.
- The tests of an old version stay, unchanged.
