# Jellybean — agent instructions

Jellybean is a desktop VM manager on top of QEMU (x86_64 + AArch64 guests), built with Tauri 2
(Rust) and **Vue 3 using the Options API** + TypeScript. The full plan, technical decisions and
progress are in `PLAN.md`; user-facing docs are in `README.md` (install, build) and `docs/manual.md` (the manual).

## Work loop

Repeat until a stop condition below is hit:

1. **Read `PLAN.md`** — the Status table and the current milestone.
2. **Check the gate.** If the Status says `AWAITING_REVIEW`, or the previous milestone's
   `M<n> REVIEW — approved by user` box is not `[x]`, **stop** (see "Stopping").
3. **Pick the next subtask**: the first `- [ ]` subtask, in order, inside the current milestone.
   Skip `[~]` (blocked) ones. Never start a subtask of a later milestone.
4. **Do it** — only what the subtask describes. Keep changes small; add tests for logic.
5. **Verify**: `scripts/check.sh` must pass (from M0.1.6 on). Fix failures before continuing.
6. **Record**:
   - change its box to `- [x]`;
   - update the Status table (`Last completed subtask`, `Last updated`);
   - append a line to "Progress log": `YYYY-MM-DD · <ID> · <summary>`.
7. **Commit** locally: `git add -A && git commit -m "<ID>: <summary>"`. Never push.
8. Go to 1.

## Blocked subtasks

If a subtask cannot be done (missing tool, needs user credentials or ISOs, research says no):
mark it `- [~]`, add an indented line `BLOCKED: <reason>` under it, log it, and move on to the
next subtask. If a later subtask depends on the blocked one, block it too.

## Stopping at a milestone (mandatory)

When every subtask of the current milestone is `[x]` or `[~]`:

1. Make sure the milestone's **🧪 Testable result** really works: run the app (`npm run tauri dev`)
   and walk through it yourself as far as tooling allows. If part of it can't work, say so plainly.
2. Write `docs/reviews/M<n>.md`: what was built, a step-by-step **"How to test"** list matching the
   Testable result (exact commands and clicks), test results, blocked items with reasons, known
   issues, and anything you want the user to decide.
3. Set Status → `Milestone state` = `AWAITING_REVIEW`; add the log line `M<n> COMPLETE`.
4. Commit, then **stop working**. Do not start the next milestone. If you are running in a
   `/loop`, end the loop. Tell the user the milestone is ready for review.

Never check a `REVIEW — approved by user` box yourself; never edit the "Approved" column.

## Resuming after approval

The user checks `M<n> REVIEW — approved by user` (and the ☐ in the overview). The next agent run
then sets `Current milestone` to `M<n+1>`, `Milestone state` to `IN_PROGRESS`, and continues the loop.
If the review file got user comments, handle those first as extra subtasks (`M<n>.fix.<k>`).

## README and manual rules

- `README.md` covers what the app is, installing and building; `docs/manual.md` documents how to
  **use** it. Each milestone's last task updates them. Keep both short.
- Sections for features not built yet carry the marker `> 🚧 Planned for M<n>`. Remove the marker
  only when the feature works; describe what the app actually does, not what the plan says.
- Keep commands copy-pasteable and verified.

## Vue rules

- Components are SFCs using the **Options API**: `export default defineComponent({ props, emits, data,
  computed, watch, methods, mounted, … })`. No `<script setup>`, no `setup()`, no composables in components.
- State lives in **Pinia** options-style stores: `defineStore('name', { state, getters, actions })`;
  components use `mapState` / `mapActions` or `this.store` from `computed`.
- `v-model` on custom inputs uses the `modelValue` prop + `update:modelValue` emit.
- ESLint enforces `vue/component-api-style: ["error", ["options"]]` — do not disable it.

## Other rules

- Do not change the plan's scope on your own. If a subtask is wrong or too big, add a note
  under it (`NOTE: …`) and raise it at the milestone review; splitting into smaller
  subtasks with the same intent is fine.
- Don't create a top-level `config/` directory; `target/` is build output only.
- Never commit downloaded ISOs, disk images or secrets. Test images live in `~/.cache/jellybean-test/`.
- QEMU is invoked with argument vectors, never via a shell string.
- Original design and artwork only: inspired by UTM, but no copied assets, icons or names.
