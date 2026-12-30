# Tool design

## Neutral reference contract

A task definition describes a stable name, purpose, argument expectations, confirmation policy and possible outcomes. A proposal identifies a task and its arguments. A result communicates success, cancellation, unsupported capability or failure.

## Platform ownership

Each version maps supported tasks to its own native actions. Keep native types, API names and permission requirements in that version's actions documentation. Report unavailable tasks through neutral result states.

## User review

Needle proposes a task. The current version checks the proposal against supported tasks and requests confirmation when required. Changed arguments require a new review. Execute only the approved action.

## Future work

Agree on initial task examples and argument expectations. Document capability differences independently for Windows, macOS, Android and iPhone.
