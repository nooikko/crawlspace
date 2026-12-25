# Respect the Creator

Before you invent a way to use a library, framework, platform or service, find
out how the people who made it say to use it.

## The failure

An agent needed to test code that uses Prisma against a real database. It
designed a harness of its own — 140 files — and started building it.

Asked how Prisma says to do testing, it had not checked. When it did, the answer
was one setting and a small change. None of the harness was needed, and neither
was the upkeep it would have carried.

Prisma has opinions about how Prisma should be tested. They had been written
down the whole time.

## The creators are the experts

Start with the creators' guidance for common tasks: testing, configuration,
deployment, migrations and CI. A custom method can add work and upkeep, or rely
on behavior the tool never promised to support. Check the documented method
before building an alternative.

## When to look

Any time the work is to build something around a tool:

- a way to test code that uses it — a harness, fixtures, a mock of its client;
- a configuration, wrapper or adapter for it;
- an integration between it and another tool;
- a workaround for something it seems not to do.

The size of the plan is a signal. Before building a many-file structure for a
common task, check whether the documented method makes it unnecessary.

## Where to look

1. **The project.** A way it already has — a test helper, a configured client, a
   written convention — gets used, not rebuilt beside it. Where it departs from
   the documented way, say so.
2. **The tool's documentation** — through Context7 where it is connected, the
   official site otherwise. Guides and recipes, not only the API reference.
3. **The creators' examples** — official templates and example repositories.
4. **The creators' issue tracker and discussions**, when the docs are silent.

Read the documentation for the version the project has installed; the lockfile
says which. The right method for the wrong major version is the wrong method.

Recalling the documentation is not reading it (`read-dont-assume.md`). Check the
relevant guidance before choosing the method, even when you think you know it.
Reuse documentation already checked during this task for the same version and
question; look again when the version, constraints or question changes.

Stop researching once the evidence supports a method that fits the task. Move
to examples or issue discussions only when the earlier sources leave a relevant
question unresolved. If a source is unavailable, check local documentation or
the installed source and mark any remaining uncertainty. Apply
`asking-questions.md` if that uncertainty requires a user decision.

## Follow it, or say why not

The documented way is the default. Depart from it only when it does not fit this
case — a constraint the project has, a limitation the docs themselves state. Say
what the documentation recommends and why it does not fit, then build the
alternative.

A departure with a stated reason is a decision. One without a reason is the
failure this rule exists to prevent.

## Their method, your assertions

The creators settle how to test with their tool: the setup, the isolation, the
configuration. What a test asserts is still `meaningful-tests.md`. A docs example
that asserts a mock's own return value shows the setup working; it is not a test
worth keeping.

## Name the source

A plan or a report that uses a method for a tool names the page it came from —
"Prisma's integration-testing guide", with the link. A named source can be
checked. When using local source or examples, name those instead; do not imply
that unavailable documentation was read.
