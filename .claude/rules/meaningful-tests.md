# Meaningful Tests

A test is worth its runtime only if it catches a real regression. Before writing
one, name the regression it fails on. If you cannot, do not write it.

## The litmus

A meaningful test:

- asserts an observable behavior or a named invariant — an outcome a user, a
  caller, or a trust boundary depends on;
- fails when that behavior regresses; and
- keeps passing through a refactor that preserves the behavior.

Ask of every test: "What broken behavior turns this red?" A test with no answer
is theater. It stays green while the product is broken and adds runtime and
maintenance for nothing.

The contrast:

- `expect(events).toHaveLength(3)` names no regression. It passes when the sync
  returns three stale or wrong events.
- With the feature flag off, `expect(paidApiSpy).not.toHaveBeenCalled()` fails
  exactly when the flag stops suppressing a paid call.

## Patterns that pass while the product is broken

- **Count or length only** — `toHaveLength(n)`, `toBe(3)` on a size. Passes with
  the right count of wrong content.
- **Existence only** — `toBeDefined()`, `not.toBeNull()`. Passes when anything
  comes back, including a wrong value.
- **Was-called only** — `toHaveBeenCalled()`. Proves the code ran, not that it
  did the right thing. Asserting a side effect was *not* called, to hold a
  never-fires invariant, is legitimate.
- **Snapshot with no behavioral assertion** — locks in whatever the code emits
  today, bugs included, and passes by matching the regression.
- **Tautology** — asserting a value against itself, or asserting the mock's own
  return value. Tests the setup, not the system.
- **Assertion independent of the output** — anything that would pass whatever
  the code returned.

Count and existence checks are fine as a step on the way to a content assertion.
They are not fine as the whole test.

## Do not test what is inherent

What a tool does by definition is inherent to it — Docker carrying out an
instruction, an ORM inserting the row it was handed. Its creators' own suite
tests that. Testing it again here tests the tool, not the system.

- No: building the image and asserting that the file a `COPY` line names is
  inside it, that `ENV` set its variable, or that `docker compose up` started
  the services the compose file lists.
- Yes: the built image starts and answers its health check, and does not run as
  root.

A test that restates an instruction proves only that the tool obeyed it. It
cannot tell whether the instruction was right — it was written from the same
file — and it fails on every deliberate edit. Assert the outcome the
instruction is there for. A wrong path, a missing package or a dropped `USER`
line turns that red; a rewrite that keeps the outcome leaves it green.

An upgrade that changes something the project relies on is caught by the tests
of the code that relies on it, not by a test of the tool.

## Choose the kind of test by the failure it prevents

| Kind | The regression it catches |
|---|---|
| **unit** | One pure function or module returns the wrong output for an input — a config parser reads `'false'` as enabled. |
| **integration** | Two real components stop cooperating across a seam — a permission check no longer blocks the action behind it. |
| **contract** | The shape of a payload between separately deployed parties drifts — an API route and its client schema disagree on a field. |
| **property** | An invariant that must hold for every input breaks for some input — checked over generated inputs, not one example. |
| **metamorphic** | A relation between related inputs breaks when there is no oracle for the absolute answer — two queries differing only in stop-words stop returning the same top result. |
| **end-to-end** | A full user journey breaks across the real stack. |
| **performance** | A latency, throughput or cost budget is exceeded. Optional until scale makes the budget real. |
| **security** | A privacy or safety boundary is breached. See below. |

Two pairs blur:

- **Contract or integration.** A contract test checks the *shape* of a boundary
  with the other side absent. An integration test checks the *behavior* of both
  sides wired together.
- **Property or metamorphic.** A property test checks an invariant whose rule is
  known ("status is not approved ⇒ never executed"). A metamorphic test checks a
  relation between transformed inputs when the correct absolute answer is
  unknowable ("a paraphrased query ⇒ the same top result").

## Critical seams

Identify the boundaries affected by the change where a regression would break a
promise rather than a feature. Test the application's behavior at those
boundaries. The usual ones:

- **Consent and approval** — the application's external actions (sending,
  paying, writing to another system) stay within explicit authorization. Test
  that valid approval permits only the approved action and scope, and that
  missing, expired or revoked approval blocks it. Silence, timeout, error or
  abort cannot create approval.
- **Cost gates** — a disabled feature fires zero paid calls. Testing that the
  flag helper returns `false` is not enough; the test spies the paid client and
  asserts it was never called on the gated path.
- **Egress** — code that fetches a caller-supplied URL refuses loopback,
  link-local, private and IPv4-mapped IPv6 addresses, including on a redirect
  hop. A happy-path "returns 200" test never sees the bypass; the guard needs
  adversarial inputs.
- **Secrets** — credentials are encrypted at rest, and no secret, token or
  credential appears in a log line or an error payload.
- **Idempotency and no-loss** — replaying the same request does not act twice,
  and a failure partway does not drop data silently.

A change that touches a critical seam ships with a test that asserts the
invariant itself — "the mutation never fired" — never a proxy for it, such as
"a pending row was inserted" or "the approve function was called".

## Coverage is tiered by risk, not a percentage

A global line-coverage number is not the gate. It can be reached with theater
while the one invariant that matters stays untested. A change at 80% coverage
that leaves a critical seam unguarded does not meet the bar.

- **Critical seams** — each affected seam must have a test that fails on its
  named regression. Reuse or extend existing coverage when it protects the
  invariant.
- **Core logic** — ranking, scoring, merging, conflict resolution. Use focused
  examples for known cases and boundaries; add property tests when the input
  space or invariant warrants them, and metamorphic tests when relations between
  inputs provide a useful check without an oracle. Assert the relevant behavior,
  such as ordering or determinism. A row count alone does not do that.
- **Model output quality** — whether an LLM extracted the right facts or chose
  the right answer is judged by evaluation and inspection, not counted as
  regression coverage. The engineering invariants around those calls — gating,
  idempotency, no-loss — are still required.
- **UI** — light. Assert behavior where there is logic. No coverage number.

Use the project's existing test setup when it can catch the regression. Add a
new tool or harness only when the required coverage needs it, following
`respect-the-creator.md`. The failure being prevented determines the test, not
a preferred technique.

## Every test names its regression

Each test states the behavior it protects and the regression that turns it red,
in its name or a description beside it: "refuses a redirect to 169.254.169.254",
not "fetch_url test". A test described only by what it exercises does not meet
this rule.

Before a test goes in, check that it:

- names the behavior it protects and the regression it fails on;
- tests what the project does with a tool, not what the tool does by definition;
- is a kind the seam calls for;
- is none of the patterns above; and
- at a critical seam, asserts the invariant itself.
