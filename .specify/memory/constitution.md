<!--
SYNC IMPACT REPORT
==================
Version change: 1.0.0 → 1.0.1
Bump rationale: PATCH bump — Technology Stack lines extended with the
dependencies adopted by spec 005 (Vendor Create Experience). No principle
removed or redefined; no governance rule altered.

Modified principles: None
Modified sections:
  - Technology Stack & Quality Gates — Frontends line gains
    `@react-google-maps/api`, `@tiptap/react`, `@tiptap/starter-kit`,
    `@tiptap/extension-character-count`, `@mui/x-date-pickers`, `date-fns`
    as additionally-permitted dependencies. Backend line gains
    `sanitize-html` for whitelist HTML sanitisation.

History:
  1.0.0 → 1.0.1: spec 005 dependency additions (Vendor Create Experience)
  (uninitialized) → 1.0.0: Initial ratification. All placeholder tokens
  replaced with concrete project values.

Templates requiring updates:
  - ✅ .specify/templates/plan-template.md — no edits required.
  - ✅ .specify/templates/spec-template.md — no edits required.
  - ✅ .specify/templates/tasks-template.md — no edits required.
  - ✅ .specify/templates/checklist-template.md — no edits required.
  - ✅ README.md — no edits required (stack list lives here, not in README).

Follow-up TODOs: None.
-->

# Kuwait Experience Platform Constitution

## Core Principles

### I. Modular Domain Architecture (NON-NEGOTIABLE)

Backend code MUST be organized as feature modules under `packages/backend/src/modules/<domain>`
(e.g. `auth`, `booking`, `experience`, `vendor`, `payment`, `notification`,
`review`, `favorite`, `admin`, `s3`). Each module MUST follow the layered
NestJS structure: controllers handle HTTP only, services hold business logic,
TypeORM entities/repositories handle persistence. Cross-cutting concerns
(guards, decorators, base services, shared DTOs) live in `modules/common` and
are exposed via the global `CommonModule`. Frontend (`packages/frontend`) and
vendor frontend (`packages/vendor-frontend`) MUST mirror this domain split via
`src/modules/<feature>` folders. New business capabilities MUST be added as a
new module rather than mixed into an existing unrelated one.

**Rationale**: The codebase is a multi-tenant marketplace (customers, vendors,
admins) with distinct domains that evolve independently. Strict modular
boundaries keep ownership clear, enable scoped tests (e.g. `test:auth`,
`test:payment:*`), and let monorepo packages share patterns without leaking
internals.

### II. Type Safety & Input Validation

All source code MUST be TypeScript. No `any` is allowed at API boundaries
(controllers, DTOs, service signatures, React component props, hook return
types) — use precise types, generics, or `unknown` with a narrowing guard.
External input MUST be validated before reaching business logic:

- Backend HTTP payloads: DTOs with `class-validator` + `class-transformer`,
  enabled via the global `ValidationPipe` (whitelist + transform).
- Backend environment variables: validated by `joi` and `check-env.js` at
  startup; the process MUST fail fast on a missing/invalid variable.
- Frontend forms: `formik` + `joi` (or equivalent schema) before submission.

**Rationale**: The platform handles money (Fatoorah/KNET), authentication
tokens, and PII. Type discipline plus boundary validation are the cheapest
defense against injection, malformed payloads, and runtime crashes that would
otherwise reach customers in production.

### III. Test Discipline

Every backend module MUST ship unit tests (`*.spec.ts`, Jest) for services
and any non-trivial controller logic. Authentication and payment flows are
critical and MUST additionally have integration/e2e coverage using the
existing dedicated configs (`test:auth`, `test:payment:integration`,
`test:payment:e2e`, `test:e2e`). The `test:all` aggregate MUST pass before a
PR is merged to `main` or `develop`. Tests MUST NOT mock the module under
test; mocks are reserved for external systems (HTTP, SMS/email providers,
payment gateways, S3). Frontend changes that alter user-visible behavior
MUST include or update React Testing Library tests where a suite exists for
that area.

**Rationale**: The repository already provides isolated Jest configs per
critical concern (auth, payment unit/integration/e2e). Treating those suites
as required gates — rather than optional — is the only way to keep payment
correctness and auth safety from regressing silently.

### IV. API Contract & Documentation

Every backend HTTP endpoint MUST be declared with the project's custom
Swagger wrappers (`@ApiPost`, `@ApiAuthPost`, `@ApiGet`, `@ApiAuthGet`,
`@ApiPatch`, `@ApiAuthPatch`, `@ApiDelete`, `@ApiAuthDelete`). Plain
`@Get/@Post/...` decorators without the documentation wrapper MUST NOT be
introduced. Each endpoint MUST declare:

- A typed request DTO (or explicit "no body" form).
- A typed response DTO.
- For authenticated endpoints, the allowed `EAppRoles` set.
- A short human-readable description suitable for Swagger UI.

Breaking changes to a public DTO/route MUST be called out in the PR
description and accompanied by a frontend change in the same merge train (or
a documented compatibility window).

**Rationale**: Swagger at `/api/#/` is the contract the two frontends and
external integrators consume. Forcing every route through the wrapper layer
keeps documentation, role metadata, and response shapes in lockstep with the
code, with zero drift.

### V. Configuration Hygiene & Observability

Secrets and environment-specific values MUST live in `.env`, `.env.staging`,
or `.env.production` files and MUST NOT be committed (enforced via
`.gitignore`). Required variables MUST be declared in `check-env.js` for the
package that consumes them; `yarn check:env` MUST fail the build when a
required variable is absent. Hard-coded URLs, API keys, database
credentials, or third-party tokens in source code are forbidden.
Server-side errors MUST surface through Nest's exception filters (never
silent `try/catch` swallowing); payment, auth, and notification side effects
MUST be logged with enough context (correlation id, user id, vendor id where
applicable) to reconstruct the flow without replaying the request.

**Rationale**: The platform integrates with Fatoorah, Twilio, SendGrid,
AWS S3, and Discord OAuth. A leaked credential or a silently-swallowed
webhook failure has direct financial and trust consequences; explicit
config validation and explicit logging are the minimum bar.

## Technology Stack & Quality Gates

The stack is fixed for this repository. Changes to it require a constitution
amendment.

- **Monorepo**: Yarn workspaces + Lerna; packages live under `packages/*`
  (`backend`, `frontend`, `vendor-frontend`).
- **Backend**: NestJS 8 on Node, TypeORM 0.3 against PostgreSQL, Passport
  (Discord/JWT), `@nestjs/swagger`, `@nestjs/schedule`, `class-validator`,
  `joi`, AWS S3, SendGrid, Twilio, Fatoorah (MyFatoorah) for KNET payments,
  PDFKit, csv-stringify, `sanitize-html` (HTML allow-list sanitisation
  for vendor-supplied rich text). Default port `4200`.
- **Frontends**: React 17 + TypeScript 4 (CRA / `react-scripts` 5),
  MUI 5 + Emotion + styled-components, `react-query`, `react-router-dom` 5,
  `formik` + `joi`, `react-hot-toast`. Vendor frontend additionally uses
  `zustand` for client state, `mui-tel-input`, `@react-google-maps/api`
  (location picker), `@tiptap/react` + `@tiptap/starter-kit` +
  `@tiptap/extension-character-count` (rich-text editor for bilingual
  experience descriptions), `@mui/x-date-pickers` (date / time pickers
  shared via the `common/components/{date-picker,time-picker}` thin
  wrappers), and `date-fns` (the `AdapterDateFns` adapter). Default
  port `3000`.
- **Lint/format**: shared root `.eslintrc.yml` (airbnb + airbnb-typescript +
  prettier + react), shared `.prettierrc.yml`, max line length 140. `yarn
  lint:fix` MUST be clean before merge.
- **Database migrations**: TypeORM migrations under
  `packages/backend/src/migrations`. Schema changes MUST be expressed as a
  migration; ad-hoc `synchronize: true` in non-local environments is
  forbidden.

**Quality gates that MUST pass before merge**:

1. `yarn lint:fix` produces no errors.
2. TypeScript compilation succeeds for every touched package.
3. `yarn check:env` succeeds for any package whose env contract changed.
4. Affected Jest suites pass; for backend changes touching auth or payment,
   the corresponding `test:auth` / `test:payment:*` suite MUST pass.
5. Swagger renders without errors when the backend boots locally.

## Development Workflow & Review Process

- **Branching**: feature work happens off `develop`; releases merge into
  `main`. Branch names follow the README convention
  `<environment>/<task-type>/<task-id>/<task-name>`, where `<environment>`
  is one of `backend|frontend|vendor-frontend|contract` and `<task-type>` is
  one of `feature|bugfix|improvement|library|prerelease|release|hotfix`.
- **Commits**: Conventional prefix `<changes-type>: <Capitalised description>`
  with `<changes-type>` ∈ `feat|bug|ref`. Group changes logically (lib bumps
  separate from feature code, styles separate from logic).
- **Pull requests**: Every PR MUST (a) state which principles it touches if
  any, (b) list the test commands run, (c) include screenshots or Swagger
  diffs for user-visible/API changes, (d) be reviewed by at least one
  engineer outside the author's immediate working pair before merge.
- **Spec Kit workflow**: New features SHOULD flow through
  `/speckit-specify → /speckit-clarify (when needed) → /speckit-plan →
  /speckit-tasks → /speckit-implement`. The Constitution Check gate in the
  plan template MUST evaluate the five principles above before Phase 0
  research begins and again after Phase 1 design.
- **Hooks**: Repo-wide git hooks installed via `yarn configure:hooks` MUST
  remain enabled locally; bypassing them with `--no-verify` is forbidden
  except in a documented hotfix scenario approved in the PR.

## Governance

This constitution supersedes ad-hoc team conventions for this repository.
Where it conflicts with an external style guide, this document wins.

- **Amendments** require a PR that (a) edits this file, (b) updates the
  Sync Impact Report comment at the top, (c) bumps the version per the
  rules below, and (d) is approved by a maintainer of each affected package
  (backend, frontend, vendor-frontend) when the change touches that area.
- **Versioning policy** (semantic):
  - **MAJOR**: a principle is removed, redefined incompatibly, or a
    governance rule materially restricts/expands authority.
  - **MINOR**: a new principle or section is added, or guidance is
    materially expanded.
  - **PATCH**: clarifications, wording, typo, or formatting fixes that do
    not change meaning.
- **Compliance review**: PR reviewers MUST verify the change is consistent
  with the five Core Principles and with the Quality Gates section. Any
  deliberate deviation MUST be called out in the PR description with a
  justification; unjustified deviations are grounds to request changes.
- **Runtime guidance**: day-to-day implementation guidance lives in
  `README.md`, `packages/backend/CODESTYLE.md`, and the per-package READMEs.
  Those documents MUST stay consistent with this constitution; on conflict,
  open a PR to fix the guidance doc rather than the constitution.

**Version**: 1.0.1 | **Ratified**: 2026-04-29 | **Last Amended**: 2026-05-08
