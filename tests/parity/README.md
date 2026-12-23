# Parity results

[results.md](results.md) has one row for each [feature ID](../../docs/features/feature-parity.md). Update the row in the change that alters the behavior.

| Column | Value |
| --- | --- |
| Result | `Done`: the behavior of the owning document is present. `Absent`: a Dropped or Follow-up behavior is not present. |
| Code | The file that owns the behavior. |
| Check | The name of the unit test, `Trial` or `Reading`. |

- `Trial` needs a running overlay. The results cover it only after the test sessions on Windows and Linux.
- `Reading` has no test. The code was compared with the requirement.

A unit test does not prove behavior over Fallout 76. The person tasks of the [task list](../../docs/plan/task-list.md) own that evidence.
