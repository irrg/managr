# 0008. Browser tabs through Apple Events

2026-12-13. Accepted.

## Decision

Managr reads and switches browser tabs through Apple Events. Browser extensions come later, for signals from inside pages.

## Why

It works today, with no extension to install per browser.

## Considered

- **Extensions first.** More reach, much more to build and ship.

## Costs

- An Automation permission per browser, and only browsers Managr knows.
