# 0014. Mods stay JavaScript

2026-12-16. Accepted.

## Decision

Mods are plain JavaScript. Types come from `.d.ts` declarations and each mod's `jsconfig.json`, for editors.

## Why

QuickJS runs JavaScript; TypeScript would need a loader on every load and live reload. The types already exist, and a checker can read JS.

## Considered

- **TypeScript mods.**

## Costs

- No type check at run time. When models write mods, Managr should check them itself before installing.
